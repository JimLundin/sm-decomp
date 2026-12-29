use render::light::{AtEnd, Due, FadeCount, FadeRow, Levels, Pace, ScreenLight, Way};
use scenes::timeline::{
    self, TimelineContinuation, TimelineLight, TimelineOpportunity, TimelinePhaseProgress,
    TimelineReport, TimelineRow, TimelineState, TimelineWait, TimelineWork,
};
use scenes::title::{DemoCountdown, Rules, TitleStage};
use sound::{MusicChange, MusicRequest, MusicSet, MusicTrack};
use types::program::StepIndex;
use types::{ControllerButton, Set, set_of};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Cue {
    Load,
    Prepare,
    StartCountdown,
    CountOrLeave,
    Exit(TitleStage),
}

pub(crate) const LOAD: StepIndex = StepIndex(0);
pub(crate) const SKIP_DIM: StepIndex = StepIndex(4);
pub(crate) const PREPARE: StepIndex = StepIndex(6);
pub(crate) const BRIGHTEN: StepIndex = StepIndex(7);
pub(crate) const TITLE_WAIT: StepIndex = StepIndex(9);
pub(crate) const LEAVE: StepIndex = StepIndex(10);
const OPENING_PLAYS: StepIndex = StepIndex(12);
const DEMO_BEGINS: StepIndex = StepIndex(13);

pub(crate) fn advance(
    state: TimelineState,
    rules: Rules,
    opportunity: TimelineOpportunity<'_, Cue>,
    countdown: &mut Option<DemoCountdown>,
) -> TimelineReport<Cue> {
    let buttons = set_of([
        ControllerButton::A,
        ControllerButton::B,
        ControllerButton::Start,
    ]);
    let leave = leaving(rules);
    let rows = rows(buttons, rules, leave);
    let title = TitleTurn {
        rules,
        buttons,
        leave,
        work: opportunity.work,
        pressed: opportunity.pressed,
    };
    timeline::advance(&rows, state, opportunity, |cue, display| {
        title.phase(cue, display, countdown)
    })
}

#[derive(Clone, Copy)]
struct TitleTurn {
    rules: Rules,
    buttons: Set<ControllerButton>,
    leave: FadeRow,
    work: scenes::cut::CutEnd,
    pressed: Set<ControllerButton>,
}

impl TitleTurn {
    fn phase(
        self,
        cue: Cue,
        display: &mut TimelineLight,
        countdown: &mut Option<DemoCountdown>,
    ) -> TimelinePhaseProgress {
        match cue {
            Cue::Load if self.work.is_unfinished() => {
                display.light = ScreenLight::BLACK;
                TimelinePhaseProgress::Going
            }
            Cue::Load => {
                display.light = ScreenLight::FULL;
                TimelinePhaseProgress::Done
            }
            Cue::Prepare => TimelinePhaseProgress::Done,
            Cue::StartCountdown => {
                *countdown = Some(DemoCountdown::whole(self.rules.demo_wait));
                TimelinePhaseProgress::Done
            }
            Cue::CountOrLeave => self.counted_turn(display, countdown),
            Cue::Exit(_) => panic!("a title exit doesn't run phase work"),
        }
    }

    fn counted_turn(
        self,
        display: &mut TimelineLight,
        countdown: &mut Option<DemoCountdown>,
    ) -> TimelinePhaseProgress {
        let left = countdown.expect("title countdown").counted_down();
        *countdown = Some(left);
        if left == DemoCountdown::RAN_OUT {
            TimelinePhaseProgress::GoTo(DEMO_BEGINS)
        } else if self.pressed.intersects(&self.buttons) {
            display.fade_count = self.leave.begins();
            TimelinePhaseProgress::Done
        } else {
            TimelinePhaseProgress::Going
        }
    }
}

const fn rows(
    buttons: Set<ControllerButton>,
    rules: Rules,
    leave: FadeRow,
) -> [TimelineRow<Cue>; 14] {
    [
        phase(
            Cue::Load,
            TimelineWork::EveryCut,
            TimelineContinuation::Here,
        ),
        music(
            MusicChange::Set(MusicSet::TITLE),
            TimelineContinuation::Here,
        ),
        music(
            MusicChange::Track(MusicTrack::OPENING_THEME),
            TimelineContinuation::Here,
        ),
        TimelineRow::Wait {
            condition: TimelineWait::Press {
                buttons,
                otherwise: Some(OPENING_PLAYS),
            },
            then: TimelineContinuation::Here,
        },
        TimelineRow::Fade(
            fast(rules.fast_step, Way::Darken),
            TimelineContinuation::Here,
        ),
        music(
            MusicChange::Track(MusicTrack::TITLE_THEME),
            TimelineContinuation::NextOpportunity,
        ),
        phase(
            Cue::Prepare,
            TimelineWork::Finished,
            TimelineContinuation::NextOpportunity,
        ),
        TimelineRow::Fade(
            fast(rules.fast_step, Way::Brighten),
            TimelineContinuation::Here,
        ),
        phase(
            Cue::StartCountdown,
            TimelineWork::Finished,
            TimelineContinuation::NextOpportunity,
        ),
        phase(
            Cue::CountOrLeave,
            TimelineWork::Finished,
            TimelineContinuation::NextOpportunity,
        ),
        TimelineRow::Fade(leave, TimelineContinuation::Here),
        TimelineRow::HandOn(Cue::Exit(TitleStage::FileSelectBegins)),
        TimelineRow::HandOn(Cue::Exit(TitleStage::OpeningPlays)),
        TimelineRow::HandOn(Cue::Exit(TitleStage::DemoBegins)),
    ]
}

const fn phase(phase: Cue, when: TimelineWork, then: TimelineContinuation) -> TimelineRow<Cue> {
    TimelineRow::Phase { when, phase, then }
}

const fn music(change: MusicChange, then: TimelineContinuation) -> TimelineRow<Cue> {
    TimelineRow::Music(MusicRequest::usual(change), then)
}

const fn fast(step: Levels, way: Way) -> FadeRow {
    FadeRow {
        way,
        step,
        pace: Pace::EVERY_FRAME,
        at_end: AtEnd::Settles,
    }
}

fn leaving(rules: Rules) -> FadeRow {
    FadeRow {
        way: Way::Darken,
        step: Levels::ONE,
        pace: Pace {
            restart: FadeCount::from(rules.leave_pace.get()),
            due: Due::AtOne,
        },
        at_end: AtEnd::CountLeftAtBlack,
    }
}

#[test]
fn full_brightness_publishes_the_whole_countdown_before_the_choice() {
    let rules = Rules::REFERENCE;
    let mut countdown = None;
    let opportunity = TimelineOpportunity {
        work: scenes::cut::CutEnd::Finished,
        pressed: set_of([ControllerButton::Start]),
        music: None,
        signal: None,
    };
    let report = advance(
        TimelineState {
            position: timeline::before(BRIGHTEN),
            display: TimelineLight::unpaced(ScreenLight::Lit(
                render::light::Level::new(14).unwrap(),
            )),
        },
        rules,
        opportunity,
        &mut countdown,
    );
    assert_eq!(
        report.position,
        timeline::TimelinePosition::At(timeline::before(TITLE_WAIT))
    );
    assert_eq!(report.display.light, ScreenLight::FULL);
    assert_eq!(countdown, Some(DemoCountdown::whole(rules.demo_wait)));
}
