use data::assets::intro::{self as asset, Cue, Picture, Scene, Shows, Step};
use enum_map::enum_map;
use screens_intro::{
    DiscoveryReply, DiscoveryRequest, Dissolve, DissolveSets, FightReply, FlashbackRequest,
    FrameAwaitingReply, IndexedColour, IntroContent, Language, Letter, PictureName, Report,
    RoomTurnAwaited, Rules, Signal, TrackReply, Unsupported, begin_frame, plays,
};
use serde::{Deserialize, Serialize};
use types::intro::RoomTurnCheckpoint;
use types::intro::{
    BabyScript, Brightness, ClickTurn, FadeFrames, FadingColours, FightVisibility, Glows,
    IntroStage, IntroState, Pan, StageWait,
};
use types::{Colour, Pair, Palette};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameEnd {
    Finished {
        pressed: bool,
        track: TrackReply,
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
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct State {
    pub intro: IntroState,
    pub colours: Palette,
}

pub fn begins(language: Language) -> Result<State, Unsupported> {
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
        brightness: Brightness::BLANKED,
        fade: FadeFrames::ZERO,
    };
    admit(
        language,
        intro,
        Palette([Colour::BLACK; types::PALETTE_SLOTS]),
    )
}

pub fn admit(
    language: Language,
    intro: IntroState,
    colours: Palette,
) -> Result<State, Unsupported> {
    plays(language)?;
    Ok(State { intro, colours })
}

pub fn played(
    state: &mut State,
    frame: FrameEnd,
    content: &IntroContent,
    rules: Rules,
) -> Result<Option<Report>, Fault> {
    let FrameEnd::Finished {
        pressed,
        track,
        fight,
    } = frame
    else {
        return Ok(None);
    };
    let before = state.intro.stage;
    play_scene_frame(state, pressed, track, content, rules, |room| match fight {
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

pub fn play_scene_frame(
    state: &mut State,
    pressed: bool,
    track: TrackReply,
    content: &IntroContent,
    rules: Rules,
    room_play: impl FnOnce(&FrameAwaitingReply<'_>) -> Result<EncounterReplies, Fault>,
) -> Result<Report, Fault> {
    if state.intro.stage == IntroStage::Done {
        return Err(Fault::FlightBegins);
    }
    let mut next = state.intro.clone();
    let room = begin_frame(&mut next, pressed, track, content, rules);
    let replies = room_play(&room)?;
    let report = room.finish(replies.fight, replies.discovery);
    state.intro = next;
    if let Some(colours) = &report.colours {
        state.colours = colours.clone();
    }
    Ok(report)
}

pub fn play_work_frame(
    state: &mut State,
    pressed: bool,
    track: TrackReply,
    content: &IntroContent,
    rules: Rules,
    room_play: impl FnOnce(&FrameAwaitingReply<'_>) -> Result<FightReply, Fault>,
) -> Result<Report, Fault> {
    play_scene_frame(state, pressed, track, content, rules, |room| {
        room_play(room).map(|fight| EncounterReplies {
            fight,
            ..EncounterReplies::QUIET
        })
    })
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
    ) -> (State, Report) {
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

pub fn interrupt_work_frame(
    mut state: State,
    pressed: bool,
    track: TrackReply,
    content: &IntroContent,
    rules: Rules,
) -> Result<(PendingRoom, Report), Fault> {
    if state.intro.stage == IntroStage::Done {
        return Err(Fault::FlightBegins);
    }
    let (report, turn) = begin_frame(&mut state.intro, pressed, track, content, rules).interrupt();
    if let Some(colours) = &report.colours {
        state.colours = colours.clone();
    }
    Ok((PendingRoom { state, turn }, report))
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
            types::intro::PageScript::One => script(&scene.page_one),
            types::intro::PageScript::Two => script(&scene.page_two),
            types::intro::PageScript::Three => script(&scene.page_three),
            types::intro::PageScript::Four => script(&scene.page_four),
            types::intro::PageScript::Five => script(&scene.page_five),
            types::intro::PageScript::Six => script(&scene.page_six),
        },
        eyes: enum_map! {
            types::intro::EyesScript::Blinking => script(&scene.eyes_blinking),
            types::intro::EyesScript::Staring => script(&scene.eyes_staring),
        },
        baby: enum_map! { BabyScript::Examination => script(&scene.baby), BabyScript::Delivery => script(&scene.delivery) },
        caret: enum_map! {
            types::intro::CaretScript::Steady => script(&scene.caret_steady),
            types::intro::CaretScript::Blinking => script(&scene.caret_blinking),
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

fn script(steps: &[Step]) -> screens_intro::Script {
    steps
        .iter()
        .map(|&step| match step {
            Step::Show { shows, hold } => screens_intro::Step::Show {
                shows: match shows {
                    Shows::Nothing => screens_intro::Shows::Nothing,
                    Shows::Picture(picture) => screens_intro::Shows::Image(name(picture)),
                    Shows::Letter { glyph, at } => screens_intro::Shows::Text(Letter { glyph, at }),
                },
                hold,
            },
            Step::Back(to) => screens_intro::Step::Back(to),
            Step::Repeat { from, times } => screens_intro::Step::Repeat { from, times },
            Step::Cue(cue) => screens_intro::Step::Hand(match cue {
                Cue::PageFour => Signal::PageFour,
                Cue::WaitForDelivery => Signal::WaitForDelivery,
                Cue::WaitForExamination => Signal::WaitForExamination,
                Cue::PageFive => Signal::PageFive,
                Cue::WaitForPress => Signal::WaitForPress,
                Cue::WaitForPressThenFight => Signal::WaitForPressThenFight,
                Cue::WaitForDiscovery => Signal::WaitForDiscovery,
                Cue::CaretBlinks => Signal::CaretBlinks,
                Cue::Finish => Signal::Finish,
            }),
            Step::End => screens_intro::Step::End,
        })
        .collect()
}

fn name(picture: Picture) -> PictureName {
    PictureName(format!("{picture:?}"))
}

#[cfg(test)]
mod tests;
