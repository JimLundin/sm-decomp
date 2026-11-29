use serde::Deserialize;

use super::*;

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
    screen: (String, u8),
    countdown: Option<u16>,
    next_dim: Option<u8>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct After {
    stage: Option<String>,
    screen: Option<(String, u8)>,
    countdown: Option<u16>,
    next_dim: Option<u8>,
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
            .map_or(reference.fast_step, |k| FastStep::new(k).unwrap()),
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
    let next_dim = || DimDelay::new(before.next_dim.unwrap()).unwrap();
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
            next_dim: next_dim(),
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

fn button(name: &str) -> Button {
    match name {
        "A" => Button::A,
        "B" => Button::B,
        "X" => Button::X,
        "Y" => Button::Y,
        "L" => Button::L,
        "R" => Button::R,
        "Start" => Button::Start,
        "Select" => Button::Select,
        "Up" => Button::Up,
        "Down" => Button::Down,
        "Left" => Button::Left,
        "Right" => Button::Right,
        other => panic!("unknown button {other}"),
    }
}

fn tune(name: &str) -> TuneRequest {
    match name {
        "title-music" => TuneRequest::TitleMusic,
        "opening-theme" => TuneRequest::OpeningTheme,
        "title-theme" => TuneRequest::TitleTheme,
        other => panic!("unknown tune {other}"),
    }
}

fn frame_end(vector: &Vector) -> FrameEnd {
    let pressed = |frame: usize| -> Pressed {
        vector
            .pressed
            .get(frame)
            .map(|names| names.iter().map(|name| (button(name), true)).collect())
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

/// The differences between what the vector expects and what the model gives.
fn mismatches(vector: &Vector) -> Vec<String> {
    let before = TitleState {
        stage: stage(&vector.before),
        screen: screen(&vector.before.screen),
    };
    let outcome = end_frame(before, rules(&vector.rules), &frame_end(vector));
    let after = &vector.after;
    let report = match (outcome, after.unsupported) {
        (Err(Unsupported), true) => return Vec::new(),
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
        if Some(expected) != next_dim {
            found.push(format!("next_dim {expected} != {next_dim:?}"));
        }
    }
    let tunes: Vec<TuneRequest> = after.requests.iter().map(|name| tune(name)).collect();
    if tunes != report.tunes {
        found.push(format!("requests {tunes:?} != {:?}", report.tunes));
    }
    found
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

fn behaviour_id(name: &str) -> BehaviourId {
    catalogue()
        .values()
        .map(|behaviour| behaviour.id)
        .find(|id| format!("{id:?}") == name)
        .unwrap_or_else(|| panic!("unknown entry {name}"))
}

#[test]
fn the_catalogue_names_each_entry_once() {
    assert!(catalogue().iter().all(|(id, behaviour)| behaviour.id == id));
}

#[test]
fn every_entry_checked_by_vectors_has_a_vector() {
    let named: Vec<BehaviourId> = vectors()
        .iter()
        .flat_map(|vector| vector.entries.iter().map(|name| behaviour_id(name)))
        .collect();
    for (id, behaviour) in catalogue() {
        if behaviour.checked == types::Checked::ByVectors {
            assert!(named.contains(&id), "{id:?} has no vector");
        }
    }
}
