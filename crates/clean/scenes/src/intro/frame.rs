use crate::intro::state::{Baby, Caret, IntroStage, IntroState, RoomTurnCheckpoint, ScriptPlace};
use render::light::Progress;
use serde::{Deserialize, Serialize};
use sound::MusicReply;
use types::program::{self, StepIndex};
use types::{Pair, Px};

use crate::fade_rhythm::Rules;
use crate::flashback::FightCue;
use crate::intro::baby::{baby_crosses_the_picture, baby_leaves, baby_rises};
use crate::intro::content::IntroContent;
use crate::intro::delivery::{delivery_begins, examination_begins, page_four_begins};
use crate::intro::discovery::{
    DiscoveryReply, discovery_begins, discovery_signals, page_three_begins,
};
use crate::intro::dissolve::{Crossing, dissolve_frame};
use crate::intro::fade::{intro_ends, light_fades};
use crate::intro::flashback::{
    FightReply, battle_begins, fight_signals, hide_asked_in, page_two_begins,
};
use crate::intro::opening::{
    first_tune, intro_begins, opening_brightens, opening_darkens, opening_loads, opening_pause,
    second_tune, second_tune_loads,
};
use crate::intro::page_one::{page_one_brightens, page_one_is_made_ready, page_one_loads};
use crate::intro::pages::{
    letter_is_typed, letters_glow, page_five_begins, press_turns_the_page, take_signal,
};
use crate::intro::report::{
    DiscoveryRequest, FlashbackRequest, IntroEvent, IntroReport, ShownPicture,
};
use crate::intro::script::{IntroPictures, Letter, PictureName, Shows, walk};
use crate::intro::state::FightVisibility;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrameInputs {
    pub pressed: AdvancePress,
    pub music: MusicReply,
    pub encounters: EncounterReplies,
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

#[derive(Clone, Copy, Debug)]
pub struct ScriptContext<'a> {
    pub content: &'a IntroContent,
    pub rules: Rules,
}

pub fn step(
    state: &mut IntroState,
    inputs: &FrameInputs,
    content: &IntroContent,
    rules: Rules,
) -> IntroReport {
    begin_frame(
        state,
        inputs.pressed,
        &inputs.music,
        ScriptContext { content, rules },
    )
    .finish(inputs.encounters)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdvancePress {
    None,
    Any,
}

impl From<bool> for AdvancePress {
    fn from(pressed: bool) -> Self {
        if pressed { Self::Any } else { Self::None }
    }
}

impl AdvancePress {
    #[must_use]
    pub const fn pressed(self) -> bool {
        matches!(self, Self::Any)
    }
}

pub fn begin_frame<'frame>(
    state: &'frame mut IntroState,
    pressed: AdvancePress,
    music: &MusicReply,
    script: ScriptContext<'frame>,
) -> FrameAwaitingReply<'frame> {
    let mut frame = FrameAwaitingReply {
        state,
        script,
        report: IntroReport::empty(),
    };
    frame.advance_stage(pressed, music);
    frame
}

#[must_use = "a frame ends only when it is finished with the encounters' replies"]
#[derive(Debug)]
pub struct FrameAwaitingReply<'frame> {
    state: &'frame mut IntroState,
    script: ScriptContext<'frame>,
    report: IntroReport,
}

impl FrameAwaitingReply<'_> {
    #[must_use]
    pub const fn state(&self) -> &IntroState {
        self.state
    }

    #[must_use]
    pub const fn fight_in_front(&self) -> bool {
        matches!(self.state.fight, FightVisibility::InFront)
    }

    #[must_use]
    pub const fn samus_turn(&self) -> crate::intro::work::SamusTurn {
        crate::intro::work::SamusTurn::of(self.state.fight)
    }

    #[must_use]
    pub const fn draws_fight_weapons(&self, cue: Option<FightCue>) -> bool {
        self.fight_in_front() && !matches!(cue, Some(FightCue::HideSamus))
    }

    pub fn requests(&self) -> impl Iterator<Item = FlashbackRequest> {
        self.report
            .events
            .iter()
            .copied()
            .filter_map(flashback_request)
    }

    pub fn discovery_requests(&self) -> impl Iterator<Item = DiscoveryRequest> {
        self.report
            .events
            .iter()
            .copied()
            .filter_map(discovery_request)
    }

    #[must_use]
    pub fn finish(self, replies: EncounterReplies) -> IntroReport {
        let saved = RoomTurnAwaited::after(&self.report).saved;
        self.complete(saved, replies)
    }

    pub fn interrupt(self) -> (IntroReport, RoomTurnAwaited) {
        let turn = RoomTurnAwaited::after(&self.report);
        (self.report, turn)
    }

    pub fn hold(self) -> HeldFrame {
        let turn = RoomTurnAwaited::after(&self.report).saved;
        HeldFrame {
            stage_step: self.report,
            turn,
        }
    }

    fn complete(self, saved: RoomTurnCheckpoint, replies: EncounterReplies) -> IntroReport {
        let Self {
            state,
            script: ScriptContext { content, rules },
            mut report,
        } = self;
        saved.hide.takes_effect(state);
        fight_signals(state, replies.fight, &mut report);
        discovery_signals(state, replies.discovery, &mut report);
        baby_frame(state, content, rules, &mut report);
        caret_frame(state, content, rules, &mut report);
        page_frame(state, content, rules, &mut report);
        eyes_frame(state, content, rules, &mut report);
        letters_glow(state, &mut report);
        show_pictures(state, content, &mut report);
        report
    }
}

#[must_use = "the frame ends only when its room's turn is resumed"]
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomTurnAwaited {
    saved: RoomTurnCheckpoint,
}

impl RoomTurnAwaited {
    fn after(stage_step: &IntroReport) -> Self {
        Self::restore(RoomTurnCheckpoint {
            hide: hide_asked_in(stage_step),
        })
    }

    #[must_use]
    pub const fn checkpoint(&self) -> RoomTurnCheckpoint {
        self.saved
    }

    pub const fn restore(saved: RoomTurnCheckpoint) -> Self {
        Self { saved }
    }

    #[must_use]
    pub fn resume(
        self,
        state: &mut IntroState,
        script: ScriptContext<'_>,
        replies: EncounterReplies,
    ) -> IntroReport {
        FrameAwaitingReply {
            state,
            script,
            report: IntroReport::empty(),
        }
        .complete(self.saved, replies)
    }
}

#[must_use = "the frame ends only when its room's turn is resumed"]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeldFrame {
    pub stage_step: IntroReport,
    pub turn: RoomTurnCheckpoint,
}

impl HeldFrame {
    #[must_use]
    pub fn finish(
        self,
        state: &mut IntroState,
        script: ScriptContext<'_>,
        replies: EncounterReplies,
    ) -> IntroReport {
        FrameAwaitingReply {
            state,
            script,
            report: self.stage_step,
        }
        .complete(self.turn, replies)
    }
}

const fn flashback_request(event: IntroEvent) -> Option<FlashbackRequest> {
    let IntroEvent::Flashback(request) = event else {
        return None;
    };
    Some(request)
}

const fn discovery_request(event: IntroEvent) -> Option<DiscoveryRequest> {
    let IntroEvent::Discovery(request) = event else {
        return None;
    };
    Some(request)
}

impl FrameAwaitingReply<'_> {
    fn advance_stage(&mut self, pressed: AdvancePress, music: &MusicReply) {
        let Self {
            state,
            script: ScriptContext { content, rules },
            report,
        } = self;
        let rules = *rules;
        match state.stage {
            IntroStage::Begins => intro_begins(state, report),
            IntroStage::OpeningLoads => opening_loads(state, music),
            IntroStage::OpeningBrightens => opening_brightens(state),
            IntroStage::OpeningPause => opening_pause(state, report),
            IntroStage::FirstTune => first_tune(state, report),
            IntroStage::SecondTuneLoads => second_tune_loads(state, music),
            IntroStage::SecondTune => second_tune(state),
            IntroStage::OpeningDarkens => opening_darkens(state),
            IntroStage::PageOneMadeReady => page_one_is_made_ready(state, content, report),
            IntroStage::PageOneLoads => page_one_loads(state, music),
            IntroStage::PageOneBrightens => page_one_brightens(state),
            IntroStage::PageOneWaits if pressed.pressed() => battle_begins(state, content, report),
            IntroStage::IntoFight => dissolve_frame(state, Crossing::IntoFight, content, report),
            IntroStage::PageTwoPending => page_two_begins(state, content, report),
            IntroStage::OutOfFight => dissolve_frame(state, Crossing::OutOfFight, content, report),
            IntroStage::PageTwoWaits if pressed.pressed() => {
                discovery_begins(state, content, report);
            }
            IntroStage::IntoDiscovery => {
                dissolve_frame(state, Crossing::IntoDiscovery, content, report);
            }
            IntroStage::PageThreePending => page_three_begins(state, content, report),
            IntroStage::OutOfDiscovery => {
                dissolve_frame(state, Crossing::OutOfDiscovery, content, report);
            }
            IntroStage::PageThreeWaits if pressed.pressed() => {
                delivery_begins(state, content, report);
            }
            IntroStage::IntoDelivery => {
                dissolve_frame(state, Crossing::IntoDelivery, content, report);
            }
            IntroStage::PageFourPending => page_four_begins(state, content, report),
            IntroStage::OutOfDelivery => {
                dissolve_frame(state, Crossing::OutOfDelivery, content, report);
            }
            IntroStage::PageFourWaits if pressed.pressed() => {
                examination_begins(state, content, report);
            }
            IntroStage::ToScene => dissolve_frame(state, Crossing::ToScene, content, report),
            IntroStage::ToText => dissolve_frame(state, Crossing::ToText, content, report),
            IntroStage::ToPageFive => page_five_begins(state, content, report),
            IntroStage::WaitingForPress if pressed.pressed() => {
                press_turns_the_page(state, content, report);
            }
            IntroStage::FadingOut => fade_out(state, rules, report),
            IntroStage::PageOneWaits
            | IntroStage::PageTwoWaits
            | IntroStage::PageThreeWaits
            | IntroStage::PageFourWaits
            | IntroStage::WaitingForPress
            | IntroStage::Fight
            | IntroStage::Discovery
            | IntroStage::Delivery
            | IntroStage::Scene
            | IntroStage::Text
            | IntroStage::Done => {}
        }
    }
}

fn fade_out(state: &mut IntroState, rules: Rules, report: &mut IntroReport) {
    if light_fades(state, rules.picture_darkens()) == Progress::Done {
        intro_ends(state, report);
    }
}

fn take_picture_events(
    state: &mut IntroState,
    events: Vec<program::Event<'_, IntroPictures>>,
    rules: Rules,
    report: &mut IntroReport,
) -> Option<(StepIndex, Letter)> {
    let mut letter = None;
    for event in events {
        match event {
            program::Event::Signal(signal) => take_signal(state, *signal, rules, report),
            program::Event::Show {
                step,
                shows: Shows::Text(typed),
            } => letter = Some((step, *typed)),
            program::Event::Show { .. } | program::Event::Spawn(_) => {}
        }
    }
    letter
}

fn baby_frame(
    state: &mut IntroState,
    content: &IntroContent,
    rules: Rules,
    report: &mut IntroReport,
) {
    baby_leaves(state);
    baby_rises(state);
    baby_crosses_the_picture(state);
    let Some(baby) = state.baby else {
        return;
    };
    let ran = walk(baby.script.cursor, &content.baby[baby.script.script]);
    state.baby = ran.after.map(|cursor| Baby {
        script: ScriptPlace {
            cursor,
            ..baby.script
        },
        ..baby
    });
    take_picture_events(state, ran.handed, rules, report);
}

fn caret_frame(
    state: &mut IntroState,
    content: &IntroContent,
    rules: Rules,
    report: &mut IntroReport,
) {
    let Some(caret) = state.caret else {
        return;
    };
    let ran = walk(caret.script.cursor, &content.caret[caret.script.script]);
    state.caret = ran.after.map(|cursor| Caret {
        script: ScriptPlace {
            cursor,
            ..caret.script
        },
        ..caret
    });
    take_picture_events(state, ran.handed, rules, report);
}

fn page_frame(
    state: &mut IntroState,
    content: &IntroContent,
    rules: Rules,
    report: &mut IntroReport,
) {
    let Some(page) = state.page else {
        return;
    };
    let script = &content.pages[page.script];
    let ran = walk(page.cursor, script);
    state.page = ran.after.map(|cursor| ScriptPlace { cursor, ..page });
    if let Some((step, letter)) = take_picture_events(state, ran.handed, rules, report) {
        letter_is_typed(state, letter, script.0.get(step.next().0), report);
    }
}

fn eyes_frame(
    state: &mut IntroState,
    content: &IntroContent,
    rules: Rules,
    report: &mut IntroReport,
) {
    let Some(eyes) = state.eyes else {
        return;
    };
    let ran = walk(eyes.cursor, &content.eyes[eyes.script]);
    state.eyes = ran.after.map(|cursor| ScriptPlace { cursor, ..eyes });
    take_picture_events(state, ran.handed, rules, report);
}

fn show_pictures(state: &IntroState, content: &IntroContent, report: &mut IntroReport) {
    report.eyes = state
        .eyes
        .and_then(|eyes| content.eyes[eyes.script].showing(eyes.cursor))
        .and_then(image)
        .cloned();
    report.baby = state.baby.and_then(|baby| {
        let script = &content.baby[baby.script.script];
        placed(script.showing(baby.script.cursor)?, baby.place)
    });
    report.caret = state.caret.and_then(|caret| {
        let script = &content.caret[caret.script.script];
        placed(script.showing(caret.script.cursor)?, caret.place)
    });
}

const fn image(shows: &Shows) -> Option<&PictureName> {
    match shows {
        Shows::Image(picture) => Some(picture),
        Shows::Nothing | Shows::Text(_) => None,
    }
}

fn placed(shows: &Shows, place: Pair<Px>) -> Option<ShownPicture> {
    image(shows).map(|picture| ShownPicture {
        picture: picture.clone(),
        place,
    })
}
