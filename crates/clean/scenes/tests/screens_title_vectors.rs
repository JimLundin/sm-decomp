#![cfg(test)]

mod support;

use serde::Deserialize;
use sound::MusicRequest;
use support::Support;

use scenes::title::{
    ControllerButton, DemoCountdown, DemoWait, FadeCount, FrameEnd, LeavePace, Level, Levels,
    Rules, ScreenLight, TitleStage, TitleState, UnsupportedStage, end_frame, finish_work,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    vector: Vec<Vector>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    source: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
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
    screen: (String, u8),
    countdown: Option<u16>,
    next_dim: Option<FadeCount>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct After {
    stage: Option<String>,
    screen: Option<(String, u8)>,
    countdown: Option<u16>,
    next_dim: Option<FadeCount>,
    #[serde(default)]
    music: Vec<MusicRequest>,
    #[serde(default)]
    unsupported: Support,
}

fn vectors() -> Vec<Vector> {
    toml::from_str::<VectorFile>(&vector_file::read("screens-title").unwrap())
        .unwrap()
        .vector
}

fn rules(overrides: &RuleOverrides) -> Rules {
    let mut rules = Rules::REFERENCE;
    if let Some(k) = overrides.fast_step {
        rules.fast_step = Levels::new(k).unwrap();
    }
    if let Some(w) = overrides.demo_wait {
        rules.demo_wait = DemoWait::new(w).unwrap();
    }
    if let Some(p) = overrides.leave_pace {
        rules.leave_pace = LeavePace::new(p).unwrap();
    }
    rules
}

fn screen((light, level): &(String, u8)) -> ScreenLight {
    let level = Level::new(*level).unwrap();
    match light.as_str() {
        "blank" => ScreenLight::Blank(level),
        "lit" => ScreenLight::Lit(level),
        other => panic!("unknown screen {other}"),
    }
}

fn stage(before: &Before) -> TitleStage {
    let countdown = || DemoCountdown::new(before.countdown.unwrap()).unwrap();
    match before.stage.as_str() {
        "begun" => TitleStage::Begun,
        "loading" => TitleStage::Loading,
        "skip-dimming" => TitleStage::SkipDimming,
        "preparing" => TitleStage::Preparing,
        "brightening" => TitleStage::Brightening,
        "title-screen" => TitleStage::TitleScreen {
            countdown: countdown(),
        },
        "leaving" => TitleStage::Leaving {
            countdown: countdown(),
            next_dim: before.next_dim.unwrap(),
        },
        "opening-plays" => TitleStage::OpeningPlays,
        "demo-begins" => TitleStage::DemoBegins,
        "file-select-begins" => TitleStage::FileSelectBegins,
        other => panic!("unknown stage {other}"),
    }
}

const fn stage_name(stage: TitleStage) -> &'static str {
    match stage {
        TitleStage::Begun => "begun",
        TitleStage::Loading => "loading",
        TitleStage::SkipDimming => "skip-dimming",
        TitleStage::Preparing => "preparing",
        TitleStage::Brightening => "brightening",
        TitleStage::TitleScreen { .. } => "title-screen",
        TitleStage::Leaving { .. } => "leaving",
        TitleStage::OpeningPlays => "opening-plays",
        TitleStage::DemoBegins => "demo-begins",
        TitleStage::FileSelectBegins => "file-select-begins",
    }
}

fn button(name: &str) -> ControllerButton {
    let Some(button) = ControllerButton::from_name(name) else {
        panic!("unknown button {name}");
    };
    button
}

fn frame_end(vector: &Vector) -> FrameEnd {
    let pressed = |frame: usize| -> types::Set<ControllerButton> {
        vector
            .pressed
            .get(frame)
            .into_iter()
            .flatten()
            .map(|name| (button(name), true))
            .collect()
    };
    assert!(
        vector.pressed.len() <= vector.finished,
        "{}: more presses than finished frames",
        vector.id
    );
    match vector.finished {
        0 => FrameEnd::NoneFinished,
        1 => FrameEnd::OneFinished(pressed(0)),
        2 => FrameEnd::TwoFinished([pressed(0), pressed(1)]),
        other => panic!("{}: {other} finished frames", vector.id),
    }
}

fn mismatches(vector: &Vector) -> Vec<String> {
    let before = TitleState {
        stage: stage(&vector.before),
        screen: screen(&vector.before.screen),
    };
    let outcome = end_frame(before, rules(&vector.rules), &frame_end(vector));
    let after = &vector.after;
    let report = match (outcome, after.unsupported) {
        (Err(UnsupportedStage), Support::Unsupported) => return Vec::new(),
        (Ok(report), Support::Supported) => report,
        (outcome, _) => return Vec::from([format!("outcome {outcome:?}")]),
    };
    let state = report.state;
    let mut found = Vec::new();
    if let Some(expected) = &after.stage
        && expected != stage_name(state.stage)
    {
        found.push(format!("stage {expected} != {:?}", state.stage));
    }
    if let Some(expected) = &after.screen
        && screen(expected) != state.screen
    {
        found.push(format!("screen {expected:?} != {:?}", state.screen));
    }
    if let Some(expected) = after.countdown
        && Some(expected) != state.stage.countdown().map(DemoCountdown::get)
    {
        found.push(format!("countdown {expected} != {:?}", state.stage));
    }
    if let Some(expected) = after.next_dim {
        let next_dim = if let TitleStage::Leaving { next_dim, .. } = state.stage {
            Some(next_dim.get())
        } else {
            None
        };
        if Some(expected.get()) != next_dim {
            found.push(format!("next_dim {} != {next_dim:?}", expected.get()));
        }
    }
    if after.music != report.music {
        found.push(format!("music {:?} != {:?}", after.music, report.music));
    }
    if vector.id == "R-two-frames" {
        let FrameEnd::TwoFinished([first, second]) = frame_end(vector) else {
            panic!("the cut finishes two works");
        };
        let rules = rules(&vector.rules);
        let first = finish_work(before, rules, &first).expect("the first work finishes");
        let second = finish_work(first.state, rules, &second).expect("the second work finishes");
        assert_eq!(first.music, after.music, "the title set then opening theme");
        assert!(second.music.is_empty(), "the second work makes no offer");
        assert_eq!(second.state, report.state);
    }
    found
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
        assert!(saved.contains("countdown = 899"), "{saved}");
        assert!(saved.contains(&format!("next_dim = {count}")), "{saved}");
        assert_eq!(toml::from_str::<TitleState>(&saved).unwrap(), state);
    }

    let invalid =
        "stage = { Leaving = { countdown = 32768, next_dim = 2 } }\nscreen = { Lit = 15 }";
    assert!(toml::from_str::<TitleState>(invalid).is_err());
}

#[test]
fn every_vector_passes() {
    let vectors = vectors();
    assert!(!vectors.is_empty());
    let failures: Vec<String> = vectors
        .iter()
        .filter_map(|vector| {
            assert!(
                ["recorded", "constructed"].contains(&vector.source.as_str()),
                "{}: unknown source {}",
                vector.id,
                vector.source
            );
            let found = mismatches(vector);
            if found.is_empty() {
                None
            } else {
                Some(format!("{}: {}", vector.id, found.join("; ")))
            }
        })
        .collect();
    assert!(
        failures.is_empty(),
        "failing vectors:\n{}",
        failures.join("\n")
    );
}
