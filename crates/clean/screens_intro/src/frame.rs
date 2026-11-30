use types::intro::{Baby, Caret, IntroStage, IntroState, RoomTurnCheckpoint, ScriptPlace};
use types::{Pair, Px};

use crate::baby::{baby_crosses_the_picture, baby_leaves, baby_rises};
use crate::content::IntroContent;
use crate::delivery::{delivery_begins, examination_begins, page_four_begins};
use crate::discovery::{DiscoveryReply, discovery_begins, discovery_signals, page_three_begins};
use crate::dissolve::{Crossing, dissolve_frame};
use crate::fade::{intro_ends, picture_darkens};
use crate::flashback::{FightReply, battle_begins, fight_signals, hide_asked_in, page_two_begins};
use crate::music::TrackReply;
use crate::opening::{
    first_tune, intro_begins, opening_brightens, opening_darkens, opening_loads, opening_pause,
    second_tune, second_tune_loads,
};
use crate::page_one::{page_one_brightens, page_one_is_made_ready, page_one_loads};
use crate::pages::{
    letter_is_typed, letters_glow, page_five_begins, press_turns_the_page, take_signal,
};
use crate::report::{DiscoveryRequest, FlashbackRequest, IntroEvent, Report, ShownPicture};
use crate::rules::Rules;
use crate::script::{PictureName, Ran, Shows, Step, run, showing};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameInputs {
    pub pressed: bool,
    pub track: TrackReply,
    pub fight: FightReply,
    pub discovery: DiscoveryReply,
}

pub fn step(
    state: &mut IntroState,
    inputs: FrameInputs,
    content: &IntroContent,
    rules: Rules,
) -> Report {
    begin_frame(state, inputs.pressed, inputs.track, content, rules)
        .finish(inputs.fight, inputs.discovery)
}

pub fn begin_frame<'frame>(
    state: &'frame mut IntroState,
    pressed: bool,
    track: TrackReply,
    content: &'frame IntroContent,
    rules: Rules,
) -> FrameAwaitingReply<'frame> {
    let mut report = Report::empty();
    stage_step(state, pressed, track, content, rules, &mut report);
    FrameAwaitingReply {
        state,
        content,
        rules,
        report,
    }
}

#[must_use = "a frame ends only when it is finished with the encounters' replies"]
#[derive(Debug)]
pub struct FrameAwaitingReply<'frame> {
    state: &'frame mut IntroState,
    content: &'frame IntroContent,
    rules: Rules,
    report: Report,
}

impl FrameAwaitingReply<'_> {
    #[must_use]
    pub const fn state(&self) -> &IntroState {
        self.state
    }

    pub fn requests(&self) -> impl Iterator<Item = FlashbackRequest> {
        self.report.events.iter().filter_map(|event| {
            if let IntroEvent::Flashback(request) = event {
                Some(*request)
            } else {
                None
            }
        })
    }

    pub fn discovery_requests(&self) -> impl Iterator<Item = DiscoveryRequest> {
        self.report.events.iter().filter_map(|event| {
            if let IntroEvent::Discovery(request) = event {
                Some(*request)
            } else {
                None
            }
        })
    }

    #[must_use]
    pub fn finish(self, fight: FightReply, discovery: DiscoveryReply) -> Report {
        let Self {
            state,
            content,
            rules,
            mut report,
        } = self;
        RoomTurnAwaited::after(&report).complete(
            state,
            content,
            rules,
            fight,
            discovery,
            &mut report,
        );
        report
    }

    pub fn interrupt(self) -> (Report, RoomTurnAwaited) {
        let turn = RoomTurnAwaited::after(&self.report);
        (self.report, turn)
    }
}

#[must_use = "the frame ends only when its room's turn is resumed"]
#[derive(Debug, PartialEq, Eq)]
pub struct RoomTurnAwaited {
    saved: RoomTurnCheckpoint,
}

impl RoomTurnAwaited {
    fn after(stage_step: &Report) -> Self {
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
        content: &IntroContent,
        rules: Rules,
        fight: FightReply,
        discovery: DiscoveryReply,
    ) -> Report {
        let mut report = Report::empty();
        self.complete(state, content, rules, fight, discovery, &mut report);
        report
    }

    fn complete(
        self,
        state: &mut IntroState,
        content: &IntroContent,
        rules: Rules,
        fight: FightReply,
        discovery: DiscoveryReply,
        report: &mut Report,
    ) {
        self.saved.hide.takes_effect(state);
        fight_signals(state, fight, report);
        discovery_signals(state, discovery, report);
        baby_frame(state, content, rules, report);
        caret_frame(state, content, rules, report);
        page_frame(state, content, rules, report);
        eyes_frame(state, content, rules, report);
        letters_glow(state, report);
        show_pictures(state, content, report);
    }
}

fn stage_step(
    state: &mut IntroState,
    pressed: bool,
    track: TrackReply,
    content: &IntroContent,
    rules: Rules,
    report: &mut Report,
) {
    match state.stage {
        IntroStage::Begins => intro_begins(state, report),
        IntroStage::OpeningLoads => opening_loads(state, track),
        IntroStage::OpeningBrightens => opening_brightens(state),
        IntroStage::OpeningPause => opening_pause(state, report),
        IntroStage::FirstTune => first_tune(state, report),
        IntroStage::SecondTuneLoads => second_tune_loads(state, track),
        IntroStage::SecondTune => second_tune(state),
        IntroStage::OpeningDarkens => opening_darkens(state),
        IntroStage::PageOneMadeReady => page_one_is_made_ready(state, content, report),
        IntroStage::PageOneLoads => page_one_loads(state, track),
        IntroStage::PageOneBrightens => page_one_brightens(state),
        IntroStage::PageOneWaits => {
            if pressed {
                battle_begins(state, content, report);
            }
        }
        IntroStage::IntoFight => dissolve_frame(state, Crossing::IntoFight, content, report),
        IntroStage::PageTwoPending => page_two_begins(state, content, report),
        IntroStage::OutOfFight => dissolve_frame(state, Crossing::OutOfFight, content, report),
        IntroStage::PageTwoWaits => {
            if pressed {
                discovery_begins(state, content, report);
            }
        }
        IntroStage::IntoDiscovery => {
            dissolve_frame(state, Crossing::IntoDiscovery, content, report);
        }
        IntroStage::PageThreePending => page_three_begins(state, content, report),
        IntroStage::OutOfDiscovery => {
            dissolve_frame(state, Crossing::OutOfDiscovery, content, report);
        }
        IntroStage::PageThreeWaits => {
            if pressed {
                delivery_begins(state, content, report);
            }
        }
        IntroStage::IntoDelivery => {
            dissolve_frame(state, Crossing::IntoDelivery, content, report);
        }
        IntroStage::PageFourPending => page_four_begins(state, content, report),
        IntroStage::OutOfDelivery => {
            dissolve_frame(state, Crossing::OutOfDelivery, content, report);
        }
        IntroStage::PageFourWaits => {
            if pressed {
                examination_begins(state, content, report);
            }
        }
        IntroStage::ToScene => dissolve_frame(state, Crossing::ToScene, content, report),
        IntroStage::ToText => dissolve_frame(state, Crossing::ToText, content, report),
        IntroStage::ToPageFive => page_five_begins(state, content, report),
        IntroStage::WaitingForPress => {
            if pressed {
                press_turns_the_page(state, content, report);
            }
        }
        IntroStage::FadingOut => {
            picture_darkens(state, rules);
            intro_ends(state, report);
        }
        IntroStage::Fight
        | IntroStage::Discovery
        | IntroStage::Delivery
        | IntroStage::Scene
        | IntroStage::Text
        | IntroStage::Done => {}
    }
}

fn take_signals(state: &mut IntroState, ran: &Ran, rules: Rules, report: &mut Report) {
    for &signal in &ran.signals {
        take_signal(state, signal, rules, report);
    }
}

fn baby_frame(state: &mut IntroState, content: &IntroContent, rules: Rules, report: &mut Report) {
    baby_leaves(state);
    baby_rises(state);
    baby_crosses_the_picture(state);
    let Some(baby) = state.baby else {
        return;
    };
    let ran = run(baby.script.progress, &content.baby[baby.script.script]);
    state.baby = ran.progress.map(|progress| Baby {
        script: ScriptPlace {
            progress,
            ..baby.script
        },
        ..baby
    });
    take_signals(state, &ran, rules, report);
}

fn caret_frame(state: &mut IntroState, content: &IntroContent, rules: Rules, report: &mut Report) {
    let Some(caret) = state.caret else {
        return;
    };
    let ran = run(caret.script.progress, &content.caret[caret.script.script]);
    state.caret = ran.progress.map(|progress| Caret {
        script: ScriptPlace {
            progress,
            ..caret.script
        },
        ..caret
    });
    take_signals(state, &ran, rules, report);
}

fn page_frame(state: &mut IntroState, content: &IntroContent, rules: Rules, report: &mut Report) {
    let Some(page) = state.page else {
        return;
    };
    let script = &content.pages[page.script];
    let ran = run(page.progress, script);
    state.page = ran
        .progress
        .map(|progress| ScriptPlace { progress, ..page });
    take_signals(state, &ran, rules, report);
    let Some(began) = ran.began else {
        return;
    };
    if let Some(Step::Show {
        shows: Shows::Text(letter),
        ..
    }) = script.get(began)
    {
        letter_is_typed(state, *letter, script.get(began.wrapping_add(1)), report);
    }
}

fn eyes_frame(state: &mut IntroState, content: &IntroContent, rules: Rules, report: &mut Report) {
    let Some(eyes) = state.eyes else {
        return;
    };
    let ran = run(eyes.progress, &content.eyes[eyes.script]);
    state.eyes = ran
        .progress
        .map(|progress| ScriptPlace { progress, ..eyes });
    take_signals(state, &ran, rules, report);
}

fn show_pictures(state: &IntroState, content: &IntroContent, report: &mut Report) {
    report.eyes = state
        .eyes
        .and_then(|eyes| image(showing(eyes.progress, &content.eyes[eyes.script])))
        .cloned();
    report.baby = state.baby.and_then(|baby| {
        let script = &content.baby[baby.script.script];
        placed(showing(baby.script.progress, script), baby.place)
    });
    report.caret = state.caret.and_then(|caret| {
        let script = &content.caret[caret.script.script];
        placed(showing(caret.script.progress, script), caret.place)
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
