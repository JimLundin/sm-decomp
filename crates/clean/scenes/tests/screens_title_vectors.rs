#![cfg(test)]

mod menu_frames;
mod support;

use serde::Deserialize;
use sound::MusicRequest;
use support::Support;

use scenes::title::{
    DemoCountdown, DemoWait, FadeCount, FrameEnd, LeavePace, Level, Levels, Rules, ScreenLight,
    TitleReport, TitleStage, TitleState, UnsupportedStage, end_frame, finish_work,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    source: String,
    entries: Vec<String>,
    #[serde(default)]
    rules: RuleOverrides,
    before: Before,
    finished: usize,
    #[serde(default)]
    pressed: Vec<Vec<String>>,
    after: After,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct RuleOverrides {
    fast_step: Option<u8>,
    demo_wait: Option<u16>,
    leave_pace: Option<u8>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Before {
    stage: String,
    screen: ScreenRow,
    countdown: Option<u16>,
    next_dim: Option<FadeCount>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct After {
    stage: Option<String>,
    screen: Option<ScreenRow>,
    countdown: Option<u16>,
    next_dim: Option<FadeCount>,
    #[serde(default)]
    music: Vec<MusicRequest>,
    support: Support,
}

fn vectors() -> vector_file::NonEmpty<Vector> {
    vector_file::load_vectors("screens-title").expect("the vector file reads")
}

fn rules(overrides: &RuleOverrides) -> Rules {
    let reference = Rules::REFERENCE;
    Rules {
        fast_step: match overrides.fast_step {
            Some(step) => Levels::new(step).unwrap(),
            None => reference.fast_step,
        },
        demo_wait: match overrides.demo_wait {
            Some(wait) => DemoWait::new(wait).unwrap(),
            None => reference.demo_wait,
        },
        leave_pace: match overrides.leave_pace {
            Some(pace) => LeavePace::new(pace).unwrap(),
            None => reference.leave_pace,
        },
    }
}

#[derive(Deserialize)]
struct ScreenRow {
    light: String,
    level: u8,
}

impl ScreenRow {
    fn screen(&self) -> ScreenLight {
        let brightness = Level::new(self.level).unwrap();
        let found = match self.light.as_str() {
            "blank" => Some(ScreenLight::Blank(brightness)),
            "lit" => Some(ScreenLight::Lit(brightness)),
            _ => None,
        };
        assert_ne!(found, None, "unknown screen {}", self.light);
        found.expect("unknown screen")
    }

    fn described(&self) -> String {
        format!("({:?}, {})", self.light, self.level)
    }
}

const STAGE_BEGUN: &str = "begun";
const STAGE_LOADING: &str = "loading";
const STAGE_SKIP_DIMMING: &str = "skip-dimming";
const STAGE_PREPARING: &str = "preparing";
const STAGE_BRIGHTENING: &str = "brightening";
const STAGE_TITLE_SCREEN: &str = "title-screen";
const STAGE_LEAVING: &str = "leaving";
const STAGE_OPENING_PLAYS: &str = "opening-plays";
const STAGE_DEMO_BEGINS: &str = "demo-begins";
const STAGE_FILE_SELECT: &str = "file-select-begins";

fn stage(before: &Before) -> TitleStage {
    let countdown = || DemoCountdown::new(before.countdown.unwrap()).unwrap();
    let found = match before.stage.as_str() {
        STAGE_BEGUN => Some(TitleStage::Begun),
        STAGE_LOADING => Some(TitleStage::Loading),
        STAGE_SKIP_DIMMING => Some(TitleStage::SkipDimming),
        STAGE_PREPARING => Some(TitleStage::Preparing),
        STAGE_BRIGHTENING => Some(TitleStage::Brightening),
        STAGE_TITLE_SCREEN => Some(TitleStage::TitleScreen {
            countdown: countdown(),
        }),
        STAGE_LEAVING => Some(TitleStage::Leaving {
            countdown: countdown(),
            next_dim: before.next_dim.unwrap(),
        }),
        STAGE_OPENING_PLAYS => Some(TitleStage::OpeningPlays),
        STAGE_DEMO_BEGINS => Some(TitleStage::DemoBegins),
        STAGE_FILE_SELECT => Some(TitleStage::FileSelectBegins),
        _ => None,
    };
    assert_ne!(found, None, "unknown stage {}", before.stage);
    found.expect("unknown stage")
}

fn is_stage_named(stage: TitleStage, expected: &str) -> bool {
    let name = match stage {
        TitleStage::Begun => STAGE_BEGUN,
        TitleStage::Loading => STAGE_LOADING,
        TitleStage::SkipDimming => STAGE_SKIP_DIMMING,
        TitleStage::Preparing => STAGE_PREPARING,
        TitleStage::Brightening => STAGE_BRIGHTENING,
        TitleStage::TitleScreen { .. } => STAGE_TITLE_SCREEN,
        TitleStage::Leaving { .. } => STAGE_LEAVING,
        TitleStage::OpeningPlays => STAGE_OPENING_PLAYS,
        TitleStage::DemoBegins => STAGE_DEMO_BEGINS,
        TitleStage::FileSelectBegins => STAGE_FILE_SELECT,
    };
    name == expected
}

fn frame_end(vector: &Vector) -> FrameEnd {
    assert_ne!(vector.entries.len(), 0, "{}: cites no entry", vector.id);
    let unpressed = vector.finished.checked_sub(vector.pressed.len());
    assert_ne!(
        unpressed, None,
        "{}: more presses than finished frames",
        vector.id
    );
    menu_frames::frame_end(&vector.id, vector.finished, &vector.pressed)
}

fn mismatches(vector: &Vector) -> Vec<String> {
    let before = TitleState {
        stage: stage(&vector.before),
        screen: vector.before.screen.screen(),
    };
    let outcome = end_frame(before, rules(&vector.rules), &frame_end(vector));
    match (outcome, vector.after.support) {
        (Err(UnsupportedStage { .. }), Support::Unsupported) => Vec::new(),
        (Ok(report), Support::Supported) => played_mismatches(vector, before, &report),
        (observed, _) => Vec::from([format!("outcome {observed:?}")]),
    }
}

fn played_mismatches(vector: &Vector, before: TitleState, report: &TitleReport) -> Vec<String> {
    let after = &vector.after;
    let found = state_mismatches(after, report)
        .into_iter()
        .flatten()
        .collect();
    if vector.id == "R-two-frames" {
        check_two_frames(vector, before, report);
    }
    found
}

fn state_mismatches(after: &After, report: &TitleReport) -> [Option<String>; 5] {
    let state = report.state;
    let next_dim = leaving_dim(state.stage);
    let music = if after.music == report.music {
        None
    } else {
        Some(format!("music {:?} != {:?}", after.music, report.music))
    };
    [
        after
            .stage
            .as_ref()
            .filter(|expected| !is_stage_named(state.stage, expected))
            .map(|expected| format!("stage {expected} != {:?}", state.stage)),
        after
            .screen
            .as_ref()
            .filter(|expected| expected.screen() != state.screen)
            .map(|expected| format!("screen {} != {:?}", expected.described(), state.screen)),
        after
            .countdown
            .filter(|&expected| Some(expected) != state.stage.countdown().map(DemoCountdown::get))
            .map(|expected| format!("countdown {expected} != {:?}", state.stage)),
        after
            .next_dim
            .filter(|expected| Some(expected.get()) != next_dim)
            .map(|expected| format!("next_dim {} != {next_dim:?}", expected.get())),
        music,
    ]
}

fn leaving_dim(stage: TitleStage) -> Option<u16> {
    match stage {
        TitleStage::Leaving { next_dim, .. } => Some(next_dim.get()),
        TitleStage::Begun
        | TitleStage::Loading
        | TitleStage::SkipDimming
        | TitleStage::Preparing
        | TitleStage::Brightening
        | TitleStage::TitleScreen { .. }
        | TitleStage::OpeningPlays
        | TitleStage::DemoBegins
        | TitleStage::FileSelectBegins => None,
    }
}

fn check_two_frames(vector: &Vector, before: TitleState, report: &TitleReport) {
    let after = &vector.after;
    let [first, second] = frame_end(vector)
        .two_finished()
        .expect("the cut finishes two works");
    let rules = rules(&vector.rules);
    let first_result = finish_work(before, rules, &first).expect("the first work finishes");
    let second_result =
        finish_work(first_result.state, rules, &second).expect("the second work finishes");
    assert_eq!(
        first_result.music, after.music,
        "the title set then opening theme"
    );
    assert_eq!(
        second_result.music.len(),
        0,
        "the second work makes no offer"
    );
    assert_eq!(second_result.state, report.state);
}

#[test]
fn demo_wait_requires_a_positive_count_within_range() {
    for frames in [1, 32_767] {
        let wait = DemoWait::new(frames).unwrap();
        assert_eq!(wait.get(), frames);
        assert_eq!(DemoCountdown::whole(wait).get(), frames);
    }
    assert_eq!(DemoWait::new(0), None);
    assert_eq!(DemoWait::new(32_768), None);
}

#[test]
fn leaving_pace_admits_only_its_inclusive_range() {
    for frames in [1, 128] {
        assert_eq!(LeavePace::new(frames).unwrap().get(), frames);
    }
    assert_eq!(LeavePace::new(0), None);
    assert_eq!(LeavePace::new(129), None);
}

#[test]
fn demo_countdown_includes_zero_and_stops_there() {
    assert_eq!(DemoCountdown::new(0), Some(DemoCountdown::RAN_OUT));
    assert_eq!(
        DemoCountdown::new(1).unwrap().counted_down(),
        DemoCountdown::RAN_OUT
    );
    assert_eq!(
        DemoCountdown::RAN_OUT.counted_down(),
        DemoCountdown::RAN_OUT
    );
    assert_eq!(DemoCountdown::new(32_767).unwrap().get(), 32_767);
    assert_eq!(DemoCountdown::new(32_768), None);

    let report = end_frame(
        TitleState {
            stage: TitleStage::TitleScreen {
                countdown: DemoCountdown::RAN_OUT,
            },
            screen: ScreenLight::Lit(Level::FULL),
        },
        Rules::REFERENCE,
        &FrameEnd::OneFinished(types::Set::default()),
    )
    .unwrap();
    assert_eq!(report.state.stage, TitleStage::DemoBegins);
}

#[test]
fn leaving_snapshots_keep_their_numeric_count() {
    for count in (0..=128).chain([32_768]) {
        let snapshot = format!(
            "stage = {{ Leaving = {{ countdown = 899, next_dim = {count} }} }}\nscreen = {{ Lit = 15 }}"
        );
        let state: TitleState = toml::from_str(&snapshot).unwrap();
        assert_eq!(
            state.stage,
            TitleStage::Leaving {
                countdown: DemoCountdown::new(899).unwrap(),
                next_dim: FadeCount::new(count).unwrap(),
            }
        );
        let saved = toml::to_string(&state).unwrap();
        assert_ne!(saved.find("countdown = 899"), None, "{saved}");
        assert_ne!(saved.find(&format!("next_dim = {count}")), None, "{saved}");
        assert_eq!(toml::from_str::<TitleState>(&saved).unwrap(), state);
    }

    let invalid =
        "stage = { Leaving = { countdown = 32768, next_dim = 2 } }\nscreen = { Lit = 15 }";
    assert_ne!(
        toml::from_str::<TitleState>(invalid).err(),
        None,
        "title countdown out of range"
    );
}

#[test]
fn every_vector_passes() {
    let _ = vector_file::check_cases(vectors().iter().map(checked_case))
        .expect("every vector case passes");
}

fn checked_case(vector: &Vector) -> Result<(), String> {
    vector_file::check_source(&vector.id, &vector.source).expect("the case source is recognized");
    vector_file::case_result(&vector.id, &mismatches(vector))
}
