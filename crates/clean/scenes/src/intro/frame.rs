use crate::intro::state::{
    Baby, Caret, IntroStage, IntroState, PageScript, RoomTurnCheckpoint, ScriptPlace,
};
use render::light::Progress;
use serde::{Deserialize, Serialize};
use sound::MusicReply;
use types::program::{self, StepIndex};
use types::{Pair, Px};

use crate::fade_rhythm::Rules;
use crate::flashback::FightCue;
use crate::intro::content::IntroContent;
use crate::intro::delivery::page_four_begins;
use crate::intro::discovery::{DiscoveryReply, discovery_signals, page_three_begins};
use crate::intro::dissolve::Crossing;
use crate::intro::fade::light_fades;
use crate::intro::flashback::{FightReply, fight_signals, hide_asked_in, page_two_begins};
use crate::intro::pages::letters_glow;
use crate::intro::report::{
    DiscoveryRequest, FlashbackRequest, IntroEvent, IntroReport, ShownPicture,
};
use crate::intro::script::{IntroPictures, Letter, PictureName, Script, Shows, walk};
use crate::intro::state::{FightHide, FightVisibility};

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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AdvancePress {
    None,
    Any,
}

impl AdvancePress {
    #[must_use]
    pub const fn is_pressed(self) -> bool {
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
    pub const fn is_fight_foremost(&self) -> bool {
        matches!(self.state.fight, FightVisibility::InFront)
    }

    #[must_use]
    pub const fn is_drawing_weapons(&self, cue: Option<FightCue>) -> bool {
        self.is_fight_foremost() && !matches!(cue, Some(FightCue::HideSamus))
    }

    #[must_use]
    pub fn requests(&self) -> Vec<FlashbackRequest> {
        self.report
            .events
            .iter()
            .copied()
            .filter_map(flashback_request)
            .collect()
    }

    #[must_use]
    pub fn discovery_requests(&self) -> Vec<DiscoveryRequest> {
        self.report
            .events
            .iter()
            .copied()
            .filter_map(discovery_request)
            .collect()
    }

    #[must_use]
    pub fn finish(self, replies: EncounterReplies) -> IntroReport {
        let saved = RoomTurnAwaited::after(&self.report).saved;
        self.complete(saved, replies)
    }

    pub fn interrupt(self) -> InterruptedIntroFrame {
        let turn = RoomTurnAwaited::after(&self.report);
        InterruptedIntroFrame {
            report: self.report,
            turn,
        }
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
            script,
            mut report,
        } = self;
        state.take_fight_hide(saved.hide);
        fight_signals(state, replies.fight, &mut report);
        discovery_signals(state, replies.discovery, &mut report);
        state.baby_frame(script, &mut report);
        state.caret_frame(script, &mut report);
        state.page_frame(script, &mut report);
        state.eyes_frame(script, &mut report);
        letters_glow(state, &mut report);
        report.show_pictures(state, script.content);
        report
    }
}

#[must_use = "the frame ends only when its room's turn is resumed"]
#[derive(Debug)]
pub struct InterruptedIntroFrame {
    pub report: IntroReport,
    pub turn: RoomTurnAwaited,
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
        match Crossing::at(self.state.stage) {
            Some(crossing) => {
                self.state
                    .dissolve_frame(crossing, self.script.content, &mut self.report);
            }
            None => self.advance_page(pressed, music),
        }
    }

    fn advance_page(&mut self, pressed: AdvancePress, music: &MusicReply) {
        match (self.state.stage, pressed) {
            (IntroStage::Begins, _) => self.state.intro_begins(&mut self.report),
            (IntroStage::OpeningLoads, _) => self.state.opening_loads(music),
            (IntroStage::OpeningBrightens, _) => self.state.opening_brightens(),
            (IntroStage::OpeningPause, _) => self.state.opening_pause(&mut self.report),
            (IntroStage::FirstTune, _) => self.state.first_tune(&mut self.report),
            (IntroStage::SecondTuneLoads, _) => self.state.second_tune_loads(music),
            (IntroStage::SecondTune, _) => self.state.second_tune(),
            (IntroStage::OpeningDarkens, _) => self.state.opening_darkens(),
            (IntroStage::PageOneMadeReady, _) => self
                .state
                .prepare_first_page(self.script.content, &mut self.report),
            (IntroStage::PageOneLoads, _) => self.state.page_one_loads(music),
            (IntroStage::PageOneBrightens, _) => self.state.page_one_brightens(),
            (IntroStage::PageOneWaits, AdvancePress::Any) => self
                .state
                .battle_begins(self.script.content, &mut self.report),
            (IntroStage::PageTwoPending, _) => {
                page_two_begins(self.state, self.script.content, &mut self.report);
            }
            (IntroStage::PageTwoWaits, AdvancePress::Any) => {
                self.state
                    .discovery_begins(self.script.content, &mut self.report);
            }
            (IntroStage::PageThreePending, _) => {
                page_three_begins(self.state, self.script.content, &mut self.report);
            }
            (IntroStage::PageThreeWaits, AdvancePress::Any) => {
                self.state.begin_baby_scene(
                    crate::intro::state::BabyScript::Delivery,
                    self.script.content,
                    &mut self.report,
                );
            }
            (IntroStage::PageFourPending, _) => {
                page_four_begins(self.state, self.script.content, &mut self.report);
            }
            (IntroStage::PageFourWaits, AdvancePress::Any) => {
                self.state.begin_baby_scene(
                    crate::intro::state::BabyScript::Examination,
                    self.script.content,
                    &mut self.report,
                );
            }
            (IntroStage::ToPageFive, _) => self
                .state
                .page_five_begins(self.script.content, &mut self.report),
            (IntroStage::WaitingForPress, AdvancePress::Any) => {
                self.state
                    .press_turns_the_page(self.script.content, &mut self.report);
            }
            (IntroStage::FadingOut, _) => fade_out(self.state, self.script.rules, &mut self.report),
            (
                IntroStage::PageOneWaits
                | IntroStage::PageTwoWaits
                | IntroStage::PageThreeWaits
                | IntroStage::PageFourWaits
                | IntroStage::WaitingForPress,
                AdvancePress::None,
            )
            | (
                IntroStage::IntoFight
                | IntroStage::OutOfFight
                | IntroStage::IntoDiscovery
                | IntroStage::OutOfDiscovery
                | IntroStage::IntoDelivery
                | IntroStage::OutOfDelivery
                | IntroStage::ToScene
                | IntroStage::ToText
                | IntroStage::Fight
                | IntroStage::Discovery
                | IntroStage::Delivery
                | IntroStage::Scene
                | IntroStage::Text
                | IntroStage::Done,
                _,
            ) => {}
        }
    }
}

fn fade_out(state: &mut IntroState, rules: Rules, report: &mut IntroReport) {
    if light_fades(state, rules.picture_darkens()) == Progress::Done {
        state.intro_ends(report);
    }
}

struct TypedStep {
    step: StepIndex,
    letter: Letter,
}

fn take_picture_events(
    state: &mut IntroState,
    events: Vec<program::Event<'_, IntroPictures>>,
    rules: Rules,
    report: &mut IntroReport,
) -> Option<TypedStep> {
    let typed = |latest, event| take_picture_event(state, &event, rules, report).or(latest);
    events.into_iter().fold(None, typed)
}

fn take_picture_event(
    state: &mut IntroState,
    event: &program::Event<'_, IntroPictures>,
    rules: Rules,
    report: &mut IntroReport,
) -> Option<TypedStep> {
    match *event {
        program::Event::Signal(&signal) => {
            state.take_signal(signal, rules, report);
            None
        }
        program::Event::Show {
            step,
            shows: &Shows::Text(letter),
        } => Some(TypedStep { step, letter }),
        program::Event::Show { .. } | program::Event::Spawn(_) => None,
    }
}

impl<S> ScriptPlace<S> {
    fn with_cursor(self, cursor: program::Cursor) -> Self {
        Self {
            script: self.script,
            cursor,
        }
    }

    fn shown_picture(self, script: &Script, place: Pair<Px>) -> Option<ShownPicture> {
        image(script.showing(self.cursor)?).map(|picture| ShownPicture {
            picture: picture.clone(),
            place,
        })
    }
}

impl IntroState {
    const fn take_fight_hide(&mut self, hide: FightHide) {
        if matches!(hide, FightHide::Asked) {
            self.fight = FightVisibility::Hidden;
        }
    }

    fn baby_frame(&mut self, context: ScriptContext<'_>, report: &mut IntroReport) {
        self.move_baby();
        if let Some(baby) = self.baby {
            let ran = walk(
                baby.script.cursor,
                &context.content.baby[baby.script.script],
            );
            let next = ran.after.map(|cursor| Baby {
                place: baby.place,
                script: baby.script.with_cursor(cursor),
            });
            self.baby = next;
            let _ = take_picture_events(self, ran.handed, context.rules, report);
        }
    }

    fn caret_frame(&mut self, context: ScriptContext<'_>, report: &mut IntroReport) {
        if let Some(caret) = self.caret {
            let ran = walk(
                caret.script.cursor,
                &context.content.caret[caret.script.script],
            );
            let next = ran.after.map(|cursor| Caret {
                place: caret.place,
                script: caret.script.with_cursor(cursor),
            });
            self.caret = next;
            let _ = take_picture_events(self, ran.handed, context.rules, report);
        }
    }

    fn page_frame(&mut self, context: ScriptContext<'_>, report: &mut IntroReport) {
        if let Some(page) = self.page {
            self.walk_page(page, context, report);
        }
    }

    fn walk_page(
        &mut self,
        page: ScriptPlace<PageScript>,
        context: ScriptContext<'_>,
        report: &mut IntroReport,
    ) {
        let script = &context.content.pages[page.script];
        let ran = walk(page.cursor, script);
        let next = ran.after.map(|cursor| page.with_cursor(cursor));
        self.page = next;
        if let Some(TypedStep { step, letter }) =
            take_picture_events(self, ran.handed, context.rules, report)
        {
            self.letter_is_typed(letter, script.step(step.next()), report);
        }
    }

    fn eyes_frame(&mut self, context: ScriptContext<'_>, report: &mut IntroReport) {
        if let Some(eyes) = self.eyes {
            let ran = walk(eyes.cursor, &context.content.eyes[eyes.script]);
            let next = ran.after.map(|cursor| eyes.with_cursor(cursor));
            self.eyes = next;
            let _ = take_picture_events(self, ran.handed, context.rules, report);
        }
    }
}

impl IntroReport {
    fn show_pictures(&mut self, state: &IntroState, content: &IntroContent) {
        self.eyes = state
            .eyes
            .and_then(|eyes| content.eyes[eyes.script].showing(eyes.cursor))
            .and_then(image)
            .cloned();
        self.baby = state.baby.and_then(|baby| baby_picture(baby, content));
        self.caret = state.caret.and_then(|caret| caret_picture(caret, content));
    }
}

fn baby_picture(baby: Baby, content: &IntroContent) -> Option<ShownPicture> {
    baby.script
        .shown_picture(&content.baby[baby.script.script], baby.place)
}

fn caret_picture(caret: Caret, content: &IntroContent) -> Option<ShownPicture> {
    caret
        .script
        .shown_picture(&content.caret[caret.script.script], caret.place)
}

const fn image(shows: &Shows) -> Option<&PictureName> {
    match shows {
        Shows::Image(picture) => Some(picture),
        Shows::Nothing | Shows::Text(_) => None,
    }
}
