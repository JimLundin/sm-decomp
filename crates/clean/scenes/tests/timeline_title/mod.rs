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
    Counting,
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

pub(crate) struct TitleAdvance {
    pub report: TimelineReport<Cue>,
    pub countdown: Option<DemoCountdown>,
}

pub(crate) fn advance(
    state: TimelineState,
    rules: Rules,
    opportunity: TimelineOpportunity<'_, Cue>,
    countdown: Option<DemoCountdown>,
) -> TitleAdvance {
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
    let mut title_countdown = TitleCountdown { left: countdown };
    let report = timeline::advance(&rows, state, opportunity, |cue, display| {
        title.phase(cue, display, &mut title_countdown)
    });
    TitleAdvance {
        report,
        countdown: title_countdown.left,
    }
}

struct TitleCountdown {
    left: Option<DemoCountdown>,
}

impl TitleCountdown {
    const fn start(&mut self, whole: DemoCountdown) {
        self.left = Some(whole);
    }

    fn count_down(&mut self) -> DemoCountdown {
        let left = self.left.expect("title countdown").counted_down();
        self.left = Some(left);
        left
    }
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
    fn load(self, display: &mut TimelineLight) -> TimelinePhaseProgress {
        if self.work.is_unfinished() {
            display.show(ScreenLight::BLACK);
            TimelinePhaseProgress::Going
        } else {
            display.show(ScreenLight::FULL);
            TimelinePhaseProgress::Done
        }
    }

    fn phase(
        self,
        cue: Cue,
        display: &mut TimelineLight,
        countdown: &mut TitleCountdown,
    ) -> TimelinePhaseProgress {
        match cue {
            Cue::Load => self.load(display),
            Cue::Prepare => TimelinePhaseProgress::Done,
            Cue::StartCountdown => {
                countdown.start(DemoCountdown::whole(self.rules.demo_wait));
                TimelinePhaseProgress::Done
            }
            other @ (Cue::Counting | Cue::Exit(_)) => {
                assert_eq!(other, Cue::Counting, "a title exit doesn't run phase work");
                self.counted_turn(display, countdown)
            }
        }
    }

    fn counted_turn(
        self,
        display: &mut TimelineLight,
        countdown: &mut TitleCountdown,
    ) -> TimelinePhaseProgress {
        let left = countdown.count_down();
        if left == DemoCountdown::RAN_OUT {
            TimelinePhaseProgress::GoTo(DEMO_BEGINS)
        } else if self.pressed.intersects(&self.buttons) {
            display.begin_fade(self.leave.begins());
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
        music_here(MusicChange::Set(MusicSet::TITLE)),
        music_here(MusicChange::Track(MusicTrack::OPENING_THEME)),
        TimelineRow::Wait {
            condition: TimelineWait::Press {
                buttons,
                otherwise: Some(OPENING_PLAYS),
            },
            then: TimelineContinuation::Here,
        },
        fade_here(fast(rules.fast_step, Way::Darken)),
        music(
            MusicChange::Track(MusicTrack::TITLE_THEME),
            TimelineContinuation::NextOpportunity,
        ),
        finished_phase(Cue::Prepare),
        fade_here(fast(rules.fast_step, Way::Brighten)),
        finished_phase(Cue::StartCountdown),
        finished_phase(Cue::Counting),
        fade_here(leave),
        TimelineRow::HandOn(Cue::Exit(TitleStage::FileSelectBegins)),
        TimelineRow::HandOn(Cue::Exit(TitleStage::OpeningPlays)),
        TimelineRow::HandOn(Cue::Exit(TitleStage::DemoBegins)),
    ]
}

const fn finished_phase(cue: Cue) -> TimelineRow<Cue> {
    phase(
        cue,
        TimelineWork::Finished,
        TimelineContinuation::NextOpportunity,
    )
}

const fn music_here(change: MusicChange) -> TimelineRow<Cue> {
    music(change, TimelineContinuation::Here)
}

const fn fade_here(fade: FadeRow) -> TimelineRow<Cue> {
    TimelineRow::Fade(fade, TimelineContinuation::Here)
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
        at_end: AtEnd::BlackCountsDown,
    }
}

#[test]
fn full_brightness_publishes_the_whole_countdown_before_the_choice() {
    let rules = Rules::REFERENCE;
    let opportunity = TimelineOpportunity {
        work: scenes::cut::CutEnd::Finished,
        pressed: set_of([ControllerButton::Start]),
        music: None,
        signal: None,
    };
    let TitleAdvance { report, countdown } = advance(
        TimelineState {
            position: timeline::before(BRIGHTEN),
            display: TimelineLight::unpaced(ScreenLight::Lit(
                render::light::Level::new(14).unwrap(),
            )),
        },
        rules,
        opportunity,
        None,
    );
    assert_eq!(
        report.position,
        timeline::TimelinePosition::At(timeline::before(TITLE_WAIT))
    );
    assert_eq!(report.display.light, ScreenLight::FULL);
    assert_eq!(countdown, Some(DemoCountdown::whole(rules.demo_wait)));
}
