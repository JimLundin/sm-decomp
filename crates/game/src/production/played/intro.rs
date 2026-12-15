use data::assets::intro::{self as asset, Scene};
use enum_map::enum_map;
use render::{Colour, Palette};
use scenes::intro::state::RoomTurnCheckpoint;
use scenes::intro::state::{
    BabyScript, ClickTurn, FadingColours, FightVisibility, Glows, IntroStage, IntroState, Pan,
    StageWait,
};
use scenes::intro::{
    DiscoveryReply, DiscoveryRequest, Dissolve, DissolveSets, FightReply, FlashbackRequest,
    FrameAwaitingReply, IndexedColour, IntroContent, IntroReport, Language, RoomTurnAwaited, Rules,
    UnsupportedLanguage, begin_frame, plays,
};
use serde::{Deserialize, Serialize};
use sound::MusicReply;
use types::Pair;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FrameEnd {
    Finished {
        pressed: bool,
        music: MusicReply,
        fight: FightInput,
    },
    Lagged,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FightInput {
    Integrated,
    Scoped(FightReply),
    ScopedScene(EncounterReplies),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    FlightBegins,
    ZebesFightRoom,
    DiscoveryRoom,
    IntroRoom(super::intro_rooms::Fault),
    ActorUnstarted,
    IntroControls,
    HurtNeighbours,
    IntroTiming,
    IntroWeapon(crate::weapons_projectiles_bridge::Fault),
    IntroShotContact,
    IntroRoomTurn,
    UnobservedMusic,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct State {
    pub intro: IntroState,
    pub colours: Palette,
}

pub fn begins(language: Language) -> Result<State, UnsupportedLanguage> {
    let intro = IntroState {
        stage: IntroStage::Begins,
        wait: StageWait::ZERO,
        colours: FadingColours::still_black(),
        dissolve: 0,
        height: 0,
        pan: Pan::AT_REST,
        fight: FightVisibility::Hidden,
        baby: None,
        page: None,
        eyes: None,
        caret: None,
        glows: Glows::none(),
        click: ClickTurn::Off,
        brightness: render::light::ScreenLight::BLACK,
        fade: render::light::FadeCount::ZERO,
    };
    admit(
        language,
        intro,
        Palette([Colour::BLACK; render::PALETTE_SLOTS]),
    )
}

pub fn admit(
    language: Language,
    intro: IntroState,
    colours: Palette,
) -> Result<State, UnsupportedLanguage> {
    plays(language)?;
    Ok(State { intro, colours })
}

pub fn played(
    state: &mut State,
    frame: FrameEnd,
    content: &IntroContent,
    rules: Rules,
) -> Result<Option<IntroReport>, Fault> {
    let FrameEnd::Finished {
        pressed,
        music,
        fight,
    } = frame
    else {
        return Ok(None);
    };
    let before = state.intro.stage;
    Script { content, rules }
        .play(state, (pressed.into(), &music), |room| match fight {
            FightInput::Integrated => without_room(before, room),
            FightInput::Scoped(fight) => Ok(EncounterReplies {
                fight,
                ..EncounterReplies::QUIET
            }),
            FightInput::ScopedScene(replies) => Ok(replies),
        })
        .map(Some)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EncounterReplies {
    pub fight: FightReply,
    pub discovery: DiscoveryReply,
}

impl EncounterReplies {
    pub const QUIET: Self = Self {
        fight: FightReply::Fighting,
        discovery: DiscoveryReply::Playing,
    };
}

pub use scenes::intro::AdvancePress;

#[derive(Clone, Copy)]
pub struct Script<'a> {
    pub content: &'a IntroContent,
    pub rules: Rules,
}

impl Script<'_> {
    pub fn play(
        self,
        state: &mut State,
        (pressed, music): (AdvancePress, &MusicReply),
        room_play: impl FnOnce(&FrameAwaitingReply<'_>) -> Result<EncounterReplies, Fault>,
    ) -> Result<IntroReport, Fault> {
        if state.intro.stage == IntroStage::Done {
            return Err(Fault::FlightBegins);
        }
        let mut next = state.intro.clone();
        let room = begin_frame(
            &mut next,
            pressed.pressed(),
            music,
            self.content,
            self.rules,
        );
        let replies = room_play(&room)?;
        let report = room.finish(replies.fight, replies.discovery);
        state.intro = next;
        if let Some(colours) = &report.colours {
            state.colours = colours.clone();
        }
        Ok(report)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct PendingRoom {
    state: State,
    turn: RoomTurnAwaited,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PendingRoomCheckpoint {
    state: State,
    turn: RoomTurnCheckpoint,
}

impl PendingRoom {
    #[must_use]
    pub const fn state(&self) -> &State {
        &self.state
    }

    #[must_use]
    pub fn checkpoint(&self) -> PendingRoomCheckpoint {
        PendingRoomCheckpoint {
            state: self.state.clone(),
            turn: self.turn.checkpoint(),
        }
    }

    #[must_use]
    pub fn restore(saved: PendingRoomCheckpoint) -> Self {
        let PendingRoomCheckpoint { state, turn } = saved;
        Self {
            state,
            turn: RoomTurnAwaited::restore(turn),
        }
    }

    #[must_use]
    pub fn resume(
        self,
        content: &IntroContent,
        rules: Rules,
        replies: EncounterReplies,
    ) -> (State, IntroReport) {
        let Self { mut state, turn } = self;
        let report = turn.resume(
            &mut state.intro,
            content,
            rules,
            replies.fight,
            replies.discovery,
        );
        if let Some(colours) = &report.colours {
            state.colours = colours.clone();
        }
        (state, report)
    }
}

impl Script<'_> {
    pub fn interrupt(
        self,
        mut state: State,
        pressed: AdvancePress,
        music: &MusicReply,
    ) -> Result<(PendingRoom, IntroReport), Fault> {
        if state.intro.stage == IntroStage::Done {
            return Err(Fault::FlightBegins);
        }
        let (report, turn) = begin_frame(
            &mut state.intro,
            pressed.pressed(),
            music,
            self.content,
            self.rules,
        )
        .interrupt();
        if let Some(colours) = &report.colours {
            state.colours = colours.clone();
        }
        Ok((PendingRoom { state, turn }, report))
    }
}

fn without_room(
    stage: IntroStage,
    room: &FrameAwaitingReply<'_>,
) -> Result<EncounterReplies, Fault> {
    if matches!(
        stage,
        IntroStage::IntoFight
            | IntroStage::Fight
            | IntroStage::PageTwoPending
            | IntroStage::OutOfFight
    ) || room.state().fight == FightVisibility::InFront
        || room
            .requests()
            .any(|request| request == FlashbackRequest::StartZebesFight)
    {
        return Err(Fault::ZebesFightRoom);
    }
    if matches!(
        stage,
        IntroStage::IntoDiscovery
            | IntroStage::Discovery
            | IntroStage::PageThreePending
            | IntroStage::OutOfDiscovery
    ) || room
        .discovery_requests()
        .any(|request| request == DiscoveryRequest::StartDiscovery)
    {
        return Err(Fault::DiscoveryRoom);
    }
    Ok(EncounterReplies::QUIET)
}

#[must_use]
pub fn content(scene: &Scene) -> IntroContent {
    let sets = |sets: &asset::DissolveSets| DissolveSets {
        dims: sets.dims.clone(),
        brightens: sets.brightens.clone(),
    };
    let [x, y] = scene.caret_home;
    IntroContent {
        pages: enum_map! {
            scenes::intro::state::PageScript::One => scene.page_one.clone(),
            scenes::intro::state::PageScript::Two => scene.page_two.clone(),
            scenes::intro::state::PageScript::Three => scene.page_three.clone(),
            scenes::intro::state::PageScript::Four => scene.page_four.clone(),
            scenes::intro::state::PageScript::Five => scene.page_five.clone(),
            scenes::intro::state::PageScript::Six => scene.page_six.clone(),
        },
        eyes: enum_map! {
            scenes::intro::state::EyesScript::Blinking => scene.eyes_blinking.clone(),
            scenes::intro::state::EyesScript::Staring => scene.eyes_staring.clone(),
        },
        baby: enum_map! { BabyScript::Examination => scene.baby.clone(), BabyScript::Delivery => scene.delivery.clone() },
        caret: enum_map! {
            scenes::intro::state::CaretScript::Steady => scene.caret_steady.clone(),
            scenes::intro::state::CaretScript::Blinking => scene.caret_blinking.clone(),
        },
        full: scene.full.clone(),
        sets: enum_map! {
            Dissolve::IntoFight => sets(&scene.into_fight),
            Dissolve::OutOfFight => sets(&scene.out_of_fight),
            Dissolve::ToScene => sets(&scene.to_scene),
            Dissolve::ToText => sets(&scene.to_text),
        },
        text: scene.text.clone(),
        caret_colours: scene
            .caret_colours
            .iter()
            .map(|&(index, colour)| IndexedColour { index, colour })
            .collect(),
        caret_home: Pair {
            x: core::num::Wrapping(x),
            y: core::num::Wrapping(y),
        },
    }
}

#[cfg(test)]
mod tests;
