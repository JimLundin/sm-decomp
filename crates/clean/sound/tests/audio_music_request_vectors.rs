#![cfg(test)]

use std::borrow::Cow;
use std::collections::VecDeque;

use serde::{Deserialize, Deserializer};
use sound::{
    DemoPlayback, MusicChange, MusicCountdown, MusicDelay, MusicEffectHold, MusicEffectStep,
    MusicEffects, MusicHeard, MusicPass, MusicPasses, MusicPassesLeft, MusicRequest,
    MusicRequestState, MusicService, MusicSet, MusicTrack,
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
    #[expect(dead_code, reason = "the source is read by the spec check")]
    source: String,
    #[expect(dead_code, reason = "the entries are read by the spec check")]
    entries: Vec<String>,
    before: StateRow,
    passes: Option<usize>,
    #[serde(default)]
    asks: Vec<AskRow>,
    #[serde(default)]
    no_service: Vec<usize>,
    #[serde(default)]
    no_effect_step: Vec<usize>,
    changes: Vec<ChangeRow>,
    waiting: Vec<[usize; 2]>,
    held: Vec<[usize; 2]>,
    after: StateRow,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StateRow {
    waiting: Vec<RequestRow>,
    #[serde(default)]
    left_behind: Vec<RequestRow>,
    countdown: CountdownRow,
    set: String,
    track: String,
    hold: u8,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum CountdownRow {
    Named(String),
    Left(u16),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RequestRow {
    change: String,
    delay: DelayRow,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum DelayRow {
    Named(String),
    Passes(u16),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AskRow {
    pass: usize,
    requests: Vec<RequestRow>,
    #[serde(default = "inactive_demo", deserialize_with = "demo_playback")]
    demo: DemoPlayback,
}

const fn inactive_demo() -> DemoPlayback {
    DemoPlayback::Inactive
}

fn demo_playback<'de, D: Deserializer<'de>>(value: D) -> Result<DemoPlayback, D::Error> {
    bool::deserialize(value).map(DemoPlayback::from)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ChangeRow {
    pass: usize,
    change: String,
}

fn change(text: &str) -> MusicChange {
    match text.split_once(':') {
        None if text == "silence" => MusicChange::Silence,
        Some(("track", name)) => MusicChange::Track(MusicTrack::new(Cow::Owned(name.to_owned()))),
        Some(("set", name)) => MusicChange::Set(MusicSet::new(Cow::Owned(name.to_owned()))),
        _ => panic!("unknown change {text}"),
    }
}

fn delay(row: &DelayRow) -> MusicDelay {
    match row {
        DelayRow::Named(name) if name == "usual" => MusicDelay::Usual,
        DelayRow::Named(name) => panic!("unknown delay {name}"),
        DelayRow::Passes(passes) => {
            MusicDelay::After(MusicPasses::new(*passes).expect("a delay in range"))
        }
    }
}

fn request(row: &RequestRow) -> MusicRequest {
    MusicRequest {
        change: change(&row.change),
        delay: delay(&row.delay),
    }
}

fn requests(rows: &[RequestRow]) -> VecDeque<MusicRequest> {
    rows.iter().map(request).collect()
}

fn state(row: &StateRow) -> MusicRequestState {
    MusicRequestState {
        waiting: requests(&row.waiting),
        left_behind: requests(&row.left_behind),
        countdown: match &row.countdown {
            CountdownRow::Named(name) if name == "not-started" => MusicCountdown::NotStarted,
            CountdownRow::Named(name) => panic!("unknown countdown {name}"),
            CountdownRow::Left(left) => {
                MusicCountdown::Left(MusicPassesLeft::new(*left).expect("a countdown in range"))
            }
        },
        set: if row.set == "none" {
            None
        } else {
            Some(MusicSet::new(Cow::Owned(row.set.clone())))
        },
        track: if row.track == "silence" {
            MusicHeard::Silence
        } else {
            MusicHeard::Track(MusicTrack::new(Cow::Owned(row.track.clone())))
        },
        hold: MusicEffectHold::new(row.hold).expect("a hold in range"),
    }
}

fn ranges(passes: &[usize]) -> Vec<[usize; 2]> {
    let mut joined: Vec<[usize; 2]> = Vec::new();
    for &pass in passes {
        match joined.last_mut() {
            Some(last) if last[1].checked_add(1) == Some(pass) => last[1] = pass,
            _ => joined.push([pass, pass]),
        }
    }
    joined
}

struct Run {
    changes: Vec<(usize, MusicChange)>,
    waiting: Vec<usize>,
    held: Vec<usize>,
    after: MusicRequestState,
}

fn passes_named_in_range(vector: &Vector) {
    let passes = vector.passes.unwrap_or(1);
    let named = (vector.asks.iter().map(|ask| ask.pass))
        .chain(vector.no_service.iter().copied())
        .chain(vector.no_effect_step.iter().copied());
    for pass in named {
        assert!(
            pass < passes,
            "{}: pass {pass} lies beyond the vector's {passes} passes",
            vector.id
        );
    }
}

fn ask_all(music: &mut MusicRequestState, asked: Vec<(MusicRequest, DemoPlayback)>) -> bool {
    for (asked_request, demo) in asked {
        music.ask(asked_request, demo);
    }
    music.reply().waiting.is_waiting()
}

fn run(vector: &Vector) -> Run {
    passes_named_in_range(vector);
    let mut music = state(&vector.before);
    let mut outcome = Run {
        changes: Vec::new(),
        waiting: Vec::new(),
        held: Vec::new(),
        after: MusicRequestState::POWER_ON,
    };
    for pass in 0..vector.passes.unwrap_or(1) {
        let asked: Vec<(MusicRequest, DemoPlayback)> = vector
            .asks
            .iter()
            .filter(|ask| ask.pass == pass)
            .flat_map(|ask| ask.requests.iter().map(move |row| (request(row), ask.demo)))
            .collect();
        let mut waits = false;
        let report = music.pass(
            MusicPass {
                service: if vector.no_service.contains(&pass) {
                    MusicService::Skip
                } else {
                    MusicService::Run
                },
                effect_step: if vector.no_effect_step.contains(&pass) {
                    MusicEffectStep::Skip
                } else {
                    MusicEffectStep::Run
                },
            },
            |work| waits = ask_all(work, asked),
        );
        if let Some(selection) = report.selection {
            outcome.changes.push((pass, selection));
        }
        if waits {
            outcome.waiting.push(pass);
        }
        if report.effects_held == MusicEffects::Held {
            outcome.held.push(pass);
        }
    }
    outcome.after = music;
    outcome
}

fn differences(vector: &Vector) -> Vec<String> {
    let got = run(vector);
    let mut found = Vec::new();
    let changes: Vec<(usize, MusicChange)> = vector
        .changes
        .iter()
        .map(|row| (row.pass, change(&row.change)))
        .collect();
    if changes != got.changes {
        found.push(format!("changes {changes:?} != {:?}", got.changes));
    }
    if vector.waiting != ranges(&got.waiting) {
        found.push(format!(
            "waiting {:?} != {:?}",
            vector.waiting,
            ranges(&got.waiting)
        ));
    }
    if vector.held != ranges(&got.held) {
        found.push(format!("held {:?} != {:?}", vector.held, ranges(&got.held)));
    }
    let after = state(&vector.after);
    if after != got.after {
        found.push(format!("after {after:?} != {:?}", got.after));
    }
    found
}

#[test]
fn every_vector_passes() {
    let file: VectorFile =
        toml::from_str(&vector_file::read("audio-music-request").expect("the vector file"))
            .expect("the vectors parse");
    let failures: Vec<String> = file
        .vector
        .iter()
        .flat_map(|vector| {
            differences(vector)
                .into_iter()
                .map(|difference| format!("{}: {difference}", vector.id))
        })
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_saved_state_loads_as_it_was_written() {
    let mut music = MusicRequestState::POWER_ON;
    music.ask(
        MusicRequest {
            change: MusicChange::Set(MusicSet::CERES),
            delay: MusicDelay::After(MusicPasses::new(14).expect("in range")),
        },
        DemoPlayback::Inactive,
    );
    let text = toml::to_string(&music).expect("the state saves");
    let loaded: MusicRequestState = toml::from_str(&text).expect("the state loads");
    assert_eq!(loaded, music);
}
