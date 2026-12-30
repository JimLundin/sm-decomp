#![cfg(test)]

mod screen_vectors;
mod timeline_title;

use std::collections::BTreeMap;

use render::light::{AtEnd, FadeCount, FadeRow, Level, Levels, Pace, ScreenLight, Way};
use scenes::boot::{
    self, DriverUpload, FinishedFrames, LogoHoldFrames, PowerOnFrame, PowerOnState,
};
use scenes::cut::CutEnd;
use scenes::timeline::{
    self, TimelineContinuation, TimelineLight, TimelineOpportunity, TimelinePhaseProgress,
    TimelinePosition, TimelineReport, TimelineRow, TimelineState, TimelineWait, TimelineWork,
};
use scenes::title::{self, DemoCountdown, TitleStage};
use serde::Deserialize;
use sound::{
    MusicChange, MusicHeard, MusicReply, MusicRequest, MusicSet, MusicTrack, MusicWaiting,
};
use types::program::{Cursor, StepIndex};
use types::{ControllerButton, Set, set_of};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    program: Program,
    before: Sample,
    opportunities: Vec<WorkEnd>,
    after: Sample,
    continues: Option<String>,
    #[serde(default)]
    rules: Rules,
    entries: Vec<String>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Program {
    Boot,
    Title,
    PressControl,
    TrackControl,
    PhaseControl,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Rules {
    hold: Option<LogoHoldFrames>,
    fast_step: Option<Levels>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Sample {
    at: Place,
    light: LightRow,
    fade_count: Option<FadeCount>,
    hold_left: Option<LogoHoldFrames>,
    demo_countdown: Option<DemoCountdown>,
    #[serde(default)]
    offered: Vec<Track>,
    hand_on: Option<HandOn>,
    first_work: Option<FirstWork>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Place {
    Brighten,
    Hold,
    Dim,
    Upload,
    Settle,
    Load,
    SkipDim,
    Prepare,
    TitleWait,
    Leave,
    DemoBegins,
    OpeningPlays,
    Ended,
    Press,
    Offer,
    Track,
    Phase,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum LightKind {
    Blank,
    Lit,
}

#[derive(Clone, Copy, Deserialize)]
struct LightRow {
    kind: LightKind,
    level: Level,
}

impl LightRow {
    const fn light(self) -> ScreenLight {
        match self.kind {
            LightKind::Blank => ScreenLight::Blank(self.level),
            LightKind::Lit => ScreenLight::Lit(self.level),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Track {
    TitleMusic,
    OpeningTheme,
    TitleTheme,
}

impl Track {
    const fn request(self) -> MusicRequest {
        MusicRequest::usual(match self {
            Self::TitleMusic => MusicChange::Set(MusicSet::TITLE),
            Self::OpeningTheme => MusicChange::Track(MusicTrack::OPENING_THEME),
            Self::TitleTheme => MusicChange::Track(MusicTrack::TITLE_THEME),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum HandOn {
    Title,
    FileSelect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum FirstWork {
    ThisCut,
    FollowingCut,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WorkEnd {
    work: WorkKind,
    #[serde(default)]
    pressed: Vec<String>,
    signal: Option<Signal>,
    music: Option<MusicStatus>,
    phase: Option<Phase>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum WorkKind {
    Finished,
    Unfinished,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Signal {
    DriverEnded,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum MusicStatus {
    Pending,
    Ready,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Phase {
    Going,
    Done,
}

impl WorkEnd {
    const fn cut(&self) -> CutEnd {
        match self.work {
            WorkKind::Finished => CutEnd::Finished,
            WorkKind::Unfinished => CutEnd::Unfinished,
        }
    }

    fn buttons(&self) -> Set<ControllerButton> {
        self.pressed
            .iter()
            .map(|name| ControllerButton::from_name(name).expect("a named button"))
            .collect()
    }

    fn reply(&self) -> Option<MusicReply> {
        self.music.map(|status| MusicReply {
            waiting: match status {
                MusicStatus::Ready => MusicWaiting::Ready,
                MusicStatus::Pending => MusicWaiting::Pending,
            },
            set: None,
            track: MusicHeard::Silence,
        })
    }
}

const fn opportunity<T>(
    music: Option<&MusicReply>,
    work: CutEnd,
    pressed: Set<ControllerButton>,
) -> TimelineOpportunity<'_, T> {
    TimelineOpportunity {
        work,
        pressed,
        music,
        signal: None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Exit {
    Title,
    FileSelect,
    Demo,
    Opening,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WalkPosition {
    At(Cursor),
    Exit(Exit),
}

impl WalkPosition {
    const fn cursor(self) -> Option<Cursor> {
        match self {
            Self::At(cursor) => Some(cursor),
            Self::Exit(_) => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Fixture {
    position: WalkPosition,
    display: TimelineLight,
    countdown: Option<DemoCountdown>,
    boot_frames: FinishedFrames,
}

struct BootObservation {
    position: WalkPosition,
    light: ScreenLight,
    frames: FinishedFrames,
}

impl Fixture {
    fn from_sample(vector: &Vector) -> Self {
        assert_ne!(vector.entries.len(), 0, "{}: cites no entry", vector.id);
        let sample = &vector.before;
        assert_eq!(sample.offered.len(), 0, "{}", vector.id);
        assert_eq!(sample.hand_on, None, "{}", vector.id);
        Self {
            position: vector.position(sample),
            display: sample.display(),
            countdown: sample.demo_countdown,
            boot_frames: FinishedFrames::ZERO,
        }
    }

    fn advance(&mut self, vector: &Vector, work: &WorkEnd) -> Vec<MusicRequest> {
        let position = self.position.cursor();
        assert_ne!(position, None, "{} supplies work after the exit", vector.id);
        let state = TimelineState {
            position: position.expect("work arrives before the exit"),
            display: self.display,
        };
        match vector.program {
            Program::Boot => {
                assert_eq!(work.pressed.len(), 0);
                assert_eq!(work.music, None);
                assert_eq!(work.phase, None);
                let frame = PowerOnFrame {
                    work: work.cut(),
                    upload: match work.signal {
                        Some(Signal::DriverEnded) => DriverUpload::Ended,
                        None => DriverUpload::Continuing,
                    },
                };
                self.boot(vector.boot_rules(), state, frame);
                Vec::new()
            }
            Program::Title => {
                assert_eq!(work.signal, None);
                assert_eq!(work.music, None);
                assert_eq!(work.phase, None);
                let timeline_title::TitleAdvance { report, countdown } = timeline_title::advance(
                    state,
                    vector.title_rules(),
                    opportunity(None, work.cut(), work.buttons()),
                    self.countdown,
                );
                self.countdown = countdown;
                self.carry(report, title_exit)
            }
            control @ (Program::PressControl | Program::TrackControl | Program::PhaseControl) => {
                self.carry(run_control(control, state, work), no_control_exit)
            }
        }
    }

    fn boot(&mut self, rules: boot::Rules, state: TimelineState, frame: PowerOnFrame) {
        let outcome = boot::step(
            rules,
            PowerOnState {
                position: state.position,
                screen: state.display.light,
                frames: self.boot_frames,
            },
            frame,
        );
        let BootObservation {
            position,
            light,
            frames,
        } = match outcome {
            boot::Outcome::PowerOn(next) => BootObservation {
                position: WalkPosition::At(next.position),
                light: next.screen,
                frames: next.frames,
            },
            boot::Outcome::TitleBegins { screen, frames } => BootObservation {
                position: WalkPosition::Exit(Exit::Title),
                light: screen,
                frames,
            },
        };
        self.position = position;
        self.display = TimelineLight::unpaced(light);
        self.boot_frames = frames;
    }

    fn carry<T>(
        &mut self,
        report: TimelineReport<T>,
        exit: impl FnOnce(T) -> Exit,
    ) -> Vec<MusicRequest> {
        let walked = match report.position {
            TimelinePosition::At(cursor) => Some(WalkPosition::At(cursor)),
            TimelinePosition::HandOn(hand_on) => Some(WalkPosition::Exit(exit(hand_on))),
            TimelinePosition::Exhausted => None,
        };
        assert_ne!(walked, None, "the fixture ran out of rows");
        self.position = walked.expect("the fixture ran out of rows");
        self.display = report.display;
        report.music
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ControlPhase {
    Blackout,
}

const fn declared_control_exit(ControlPhase::Blackout: ControlPhase) -> Option<Exit> {
    None
}

fn no_control_exit(phase: ControlPhase) -> Exit {
    let declared = declared_control_exit(phase);
    assert_ne!(declared, None, "these controls have no declared exit");
    declared.expect("these controls have no declared exit")
}

const fn title_way_out(cue: timeline_title::Cue) -> Option<TitleStage> {
    match cue {
        timeline_title::Cue::Exit(stage) => Some(stage),
        timeline_title::Cue::Load
        | timeline_title::Cue::Prepare
        | timeline_title::Cue::StartCountdown
        | timeline_title::Cue::Counting => None,
    }
}

fn title_exit(cue: timeline_title::Cue) -> Exit {
    let way_out = title_way_out(cue);
    assert_ne!(way_out, None, "only a title way out hands on");
    title_stage_exit(way_out.expect("only a title way out hands on"))
}

const fn known_title_exit(stage: TitleStage) -> Option<Exit> {
    match stage {
        TitleStage::DemoBegins => Some(Exit::Demo),
        TitleStage::FileSelectBegins => Some(Exit::FileSelect),
        TitleStage::OpeningPlays => Some(Exit::Opening),
        TitleStage::Begun
        | TitleStage::Loading
        | TitleStage::SkipDimming
        | TitleStage::Preparing
        | TitleStage::Brightening
        | TitleStage::TitleScreen { .. }
        | TitleStage::Leaving { .. } => None,
    }
}

fn title_stage_exit(stage: TitleStage) -> Exit {
    let known = known_title_exit(stage);
    assert_ne!(known, None, "unknown title exit {stage:?}");
    known.expect("unknown title exit")
}

impl Sample {
    const fn display(&self) -> TimelineLight {
        TimelineLight {
            light: self.light.light(),
            fade_count: match self.fade_count {
                Some(count) => count,
                None => FadeCount::ZERO,
            },
        }
    }
}

impl Vector {
    fn boot_rules(&self) -> boot::Rules {
        assert_eq!(self.rules.fast_step, None, "{}", self.id);
        let reference = boot::Rules::REFERENCE;
        boot::Rules {
            hold: self.rules.hold.unwrap_or(reference.hold),
            ..reference
        }
    }

    fn title_rules(&self) -> title::Rules {
        assert_eq!(self.rules.hold, None, "{}", self.id);
        let reference = title::Rules::REFERENCE;
        title::Rules {
            fast_step: self.rules.fast_step.unwrap_or(reference.fast_step),
            ..reference
        }
    }

    fn position(&self, sample: &Sample) -> WalkPosition {
        assert_eq!(
            sample.hold_left.is_some(),
            sample.at == Place::Hold,
            "{}",
            self.id
        );
        let found = self.listed_position(sample);
        assert_ne!(
            found, None,
            "{} has an unknown program position {:?}",
            self.id, sample.at
        );
        found.expect("a known program position")
    }

    fn listed_position(&self, sample: &Sample) -> Option<WalkPosition> {
        use WalkPosition::At;

        match (self.program, sample.at) {
            (Program::Boot, Place::Brighten) => Some(At(boot::BRIGHTENING)),
            (Program::Boot, Place::Hold) => Some(At(self
                .boot_rules()
                .logo_hold_at(sample.hold_left.unwrap())
                .unwrap())),
            (Program::Boot, Place::Dim) => Some(At(boot::DIMMING)),
            (Program::Boot, Place::Upload) => Some(At(boot::SOUND_LOADING)),
            (Program::Boot, Place::Settle) => Some(At(boot::SETTLING)),
            (Program::Boot, Place::Ended) => Some(WalkPosition::Exit(Exit::Title)),
            (Program::Title, Place::Load) => Some(At(timeline::before(timeline_title::LOAD))),
            (Program::Title, Place::SkipDim) => {
                Some(At(timeline::before(timeline_title::SKIP_DIM)))
            }
            (Program::Title, Place::Prepare) => Some(At(timeline::before(timeline_title::PREPARE))),
            (Program::Title, Place::Brighten) => {
                Some(At(timeline::before(timeline_title::BRIGHTEN)))
            }
            (Program::Title, Place::TitleWait) => {
                Some(At(timeline::before(timeline_title::TITLE_WAIT)))
            }
            (Program::Title, Place::Leave) => Some(At(timeline::before(timeline_title::LEAVE))),
            (Program::Title, Place::DemoBegins) => Some(WalkPosition::Exit(Exit::Demo)),
            (Program::Title, Place::OpeningPlays) => Some(WalkPosition::Exit(Exit::Opening)),
            (Program::Title, Place::Ended) => Some(WalkPosition::Exit(Exit::FileSelect)),
            (Program::PressControl, Place::Press)
            | (Program::TrackControl, Place::Offer)
            | (Program::PhaseControl, Place::Phase) => Some(At(timeline::before(StepIndex(0)))),
            (Program::PressControl | Program::PhaseControl, Place::Brighten)
            | (Program::TrackControl, Place::Track) => Some(At(timeline::before(StepIndex(1)))),
            (Program::TrackControl, Place::Brighten) => Some(At(timeline::before(StepIndex(2)))),
            _ => None,
        }
    }

    fn check(&self, out: Fixture, sample: &Sample, music: &[MusicRequest]) {
        self.check_position(out.position, sample);
        assert_eq!(out.display.light, sample.display().light, "{}", self.id);
        if let Some(countdown) = sample.demo_countdown {
            assert_eq!(out.countdown, Some(countdown), "{}", self.id);
        }
        if let Some(fade_count) = sample.fade_count {
            assert_eq!(out.display.fade_count, fade_count, "{}", self.id);
        }
        let wanted_music: Vec<MusicRequest> =
            sample.offered.iter().map(|track| track.request()).collect();
        assert_eq!(music, wanted_music, "{}", self.id);
        let hand_on = match out.position {
            WalkPosition::Exit(Exit::Title) => Some(HandOn::Title),
            WalkPosition::Exit(Exit::FileSelect) => Some(HandOn::FileSelect),
            WalkPosition::Exit(Exit::Demo | Exit::Opening) | WalkPosition::At(_) => None,
        };
        assert_eq!(hand_on, sample.hand_on, "{}", self.id);
        assert_eq!(
            sample.first_work.is_some(),
            sample.hand_on.is_some(),
            "{}: the vector gives first work with its hand-on",
            self.id
        );
    }

    fn check_position(&self, actual: WalkPosition, sample: &Sample) {
        let left = match (self.program, actual) {
            (Program::Boot, WalkPosition::At(cursor)) => self.boot_rules().logo_hold_left(cursor),
            _ => None,
        };
        assert_eq!(left, sample.hold_left, "{}: hold left", self.id);
        if sample.at == Place::Hold {
            assert_ne!(left, None, "{}: expected a hold", self.id);
        } else {
            assert_eq!(actual, self.position(sample), "{}", self.id);
        }
    }
}

fn brighten_row() -> TimelineRow<ControlPhase> {
    let step = Levels::new(3).unwrap();
    TimelineRow::Fade(
        FadeRow {
            way: Way::Brighten,
            step,
            pace: Pace::EVERY_FRAME,
            at_end: AtEnd::Settles,
        },
        TimelineContinuation::NextOpportunity,
    )
}

fn listed_control_rows(program: Program) -> Option<Vec<TimelineRow<ControlPhase>>> {
    let brighten = brighten_row();
    match program {
        Program::PressControl => Some(Vec::from([
            TimelineRow::Wait {
                condition: TimelineWait::Press {
                    buttons: set_of([ControllerButton::A]),
                    otherwise: None,
                },
                then: TimelineContinuation::Here,
            },
            brighten,
        ])),
        Program::TrackControl => Some(Vec::from([
            TimelineRow::Music(Track::OpeningTheme.request(), TimelineContinuation::Here),
            TimelineRow::Wait {
                condition: TimelineWait::Music(MusicWaiting::Ready),
                then: TimelineContinuation::Here,
            },
            brighten,
        ])),
        Program::PhaseControl => Some(Vec::from([
            TimelineRow::Phase {
                when: TimelineWork::EveryCut,
                phase: ControlPhase::Blackout,
                then: TimelineContinuation::NextOpportunity,
            },
            brighten,
        ])),
        Program::Boot | Program::Title => None,
    }
}

fn control_rows(program: Program) -> Vec<TimelineRow<ControlPhase>> {
    let rows = listed_control_rows(program);
    assert_ne!(rows, None, "expected a control program");
    rows.expect("expected a control program")
}

fn run_control(
    program: Program,
    state: TimelineState,
    work: &WorkEnd,
) -> TimelineReport<ControlPhase> {
    assert_eq!(work.signal, None, "control rows receive no signal");
    let rows = control_rows(program);
    let reply = work.reply();
    timeline::advance(
        &rows,
        state,
        opportunity(reply.as_ref(), work.cut(), work.buttons()),
        |ControlPhase::Blackout, display| {
            display.show(ScreenLight::BLACK);
            match work.phase.expect("admitted work provides a phase reply") {
                Phase::Going => TimelinePhaseProgress::Going,
                Phase::Done => TimelinePhaseProgress::Done,
            }
        },
    )
}

#[test]
fn every_vector_passes() {
    let vectors: vector_file::NonEmpty<Vector> =
        vector_file::load_vectors("screens-timeline").expect("the vector file reads");
    let mut completed = Completed::default();
    for vector in vectors {
        completed.run(vector);
    }
}

#[derive(Default)]
struct Completed {
    fixtures: BTreeMap<String, Fixture>,
}

impl Completed {
    fn run(&mut self, vector: Vector) {
        let mut fixture = self.resumed(&vector);
        vector.check(fixture, &vector.before, &[]);
        let offered = opportunities(&vector, &mut fixture);
        vector.check(fixture, &vector.after, &offered);
        let id = vector.id;
        assert_eq!(
            self.fixtures.insert(id.clone(), fixture),
            None,
            "{id}: a repeated id"
        );
    }

    fn resumed(&self, vector: &Vector) -> Fixture {
        match &vector.continues {
            None => Fixture::from_sample(vector),
            Some(prior) => {
                let found = self.fixtures.get(prior).copied();
                assert_ne!(found, None, "{}: {prior} has not run", vector.id);
                found.expect("a prior run")
            }
        }
    }
}

fn opportunities(vector: &Vector, fixture: &mut Fixture) -> Vec<MusicRequest> {
    vector
        .opportunities
        .iter()
        .enumerate()
        .flat_map(|(index, work)| offered_music(vector, fixture, index, work))
        .collect()
}

fn offered_music(
    vector: &Vector,
    fixture: &mut Fixture,
    index: usize,
    work: &WorkEnd,
) -> Vec<MusicRequest> {
    let music = fixture.advance(vector, work);
    if vector.id == "R-title-two-works" {
        assert_eq!(Some(&music.len()), [2, 0].get(index));
    }
    music
}

const EXIT_ROWS: &[TimelineRow<TitleStage>] = &[
    TimelineRow::Phase {
        when: TimelineWork::EveryCut,
        phase: TitleStage::Preparing,
        then: TimelineContinuation::Here,
    },
    TimelineRow::HandOn(TitleStage::FileSelectBegins),
];

#[test]
fn an_unfinished_phase_can_reach_the_exit_but_the_exit_needs_finished_work() {
    fn finish_preparation(cue: TitleStage, _: &mut TimelineLight) -> TimelinePhaseProgress {
        assert_eq!(cue, TitleStage::Preparing);
        TimelinePhaseProgress::Done
    }

    let opportunity = TimelineOpportunity {
        work: CutEnd::Unfinished,
        pressed: Set::default(),
        music: None,
        signal: None,
    };
    let state = TimelineState {
        position: timeline::before(StepIndex(0)),
        display: TimelineLight::unpaced(ScreenLight::BLACK),
    };
    let report = timeline::advance(EXIT_ROWS, state, opportunity, finish_preparation);
    let expected_exit = timeline::before(StepIndex(1));
    assert_eq!(report.position, TimelinePosition::At(expected_exit));
    let at_exit = TimelineState {
        position: expected_exit,
        ..state
    };
    let finished = TimelineOpportunity {
        work: CutEnd::Finished,
        ..opportunity
    };
    let next_report = timeline::advance(EXIT_ROWS, at_exit, finished, finish_preparation);
    assert_eq!(
        next_report.position,
        TimelinePosition::HandOn(TitleStage::FileSelectBegins)
    );
    let beyond_exit = TimelineState {
        position: timeline::before(StepIndex(2)),
        ..state
    };
    let final_report = timeline::advance(EXIT_ROWS, beyond_exit, finished, finish_preparation);
    assert_eq!(final_report.position, TimelinePosition::Exhausted);
    assert_eq!(final_report.music, []);
}
