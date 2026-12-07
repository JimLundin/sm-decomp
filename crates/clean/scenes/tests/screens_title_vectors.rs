#![cfg(test)]

use serde::Deserialize;
use sound::{MusicChange, MusicDelay, MusicRequest, MusicSet, MusicTrack};

use scenes::title::{
    ControllerButton, DemoCountdown, DemoWait, FadeCount, FrameEnd, LeavePace, Level, Levels,
    Rules, ScreenLight, TitleStage, TitleState, UnsupportedStage, end_frame,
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
    requests: Vec<String>,
    #[serde(default)]
    unsupported: bool,
}

fn vectors() -> Vec<Vector> {
    toml::from_str::<VectorFile>(&vector_file::read("screens-title").unwrap())
        .unwrap()
        .vector
}

fn rules(overrides: &RuleOverrides) -> Rules {
    let reference = Rules::REFERENCE;
    Rules {
        fast_step: overrides
            .fast_step
            .map_or(reference.fast_step, |k| Levels::new(k).unwrap()),
        demo_wait: overrides
            .demo_wait
            .map_or(reference.demo_wait, |w| DemoWait::new(w).unwrap()),
        leave_pace: overrides
            .leave_pace
            .map_or(reference.leave_pace, |p| LeavePace::new(p).unwrap()),
    }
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

fn tune(name: &str) -> MusicRequest {
    MusicRequest {
        change: match name {
            "title-music" => MusicChange::Set(MusicSet::TITLE),
            "opening-theme" => MusicChange::Track(MusicTrack::OPENING_THEME),
            "title-theme" => MusicChange::Track(MusicTrack::TITLE_THEME),
            other => panic!("unknown tune {other}"),
        },
        delay: MusicDelay::Usual,
    }
}

fn frame_end(vector: &Vector) -> FrameEnd {
    let pressed = |frame: usize| -> types::Set<ControllerButton> {
        vector
            .pressed
            .get(frame)
            .map(|names| {
                names
                    .iter()
                    .map(|name| {
                        let button = ControllerButton::from_name(name)
                            .unwrap_or_else(|| panic!("unknown button {name}"));
                        (button, true)
                    })
                    .collect()
            })
            .unwrap_or_default()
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
        (Err(UnsupportedStage), true) => return Vec::new(),
        (Ok(report), false) => report,
        (outcome, _) => return vec![format!("outcome {outcome:?}")],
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
    let tunes: Vec<MusicRequest> = after.requests.iter().map(|name| tune(name)).collect();
    if tunes != report.tunes {
        found.push(format!("requests {tunes:?} != {:?}", report.tunes));
    }
    found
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
        assert!(saved.contains(&format!("next_dim = {count}")), "{saved}");
        assert_eq!(toml::from_str::<TitleState>(&saved).unwrap(), state);
    }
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
            (!found.is_empty()).then(|| format!("{}: {}", vector.id, found.join("; ")))
        })
        .collect();
    assert!(
        failures.is_empty(),
        "failing vectors:\n{}",
        failures.join("\n")
    );
}
