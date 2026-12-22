#![cfg(test)]

use std::collections::HashMap;

use player::intro_turns::EntryLock;
use scenes::playback::{
    CrossfadeCount, DemoPad, Handoff, PadAction, PadHold, PadSample, ScenePad, ScenePhase,
    SceneStart, TimelinePlace, TimelineProgress, TurnReadings, WholeX, play_turn,
};
use serde::Deserialize;
use types::Set;

const INVENTED: &str = r#"
[default]
battle = [{ turns = 1, held = ["fire"], pressed = ["fire"] }]
approach = [{ turns = 1, held = ["left"], pressed = ["left"] }]
watch = [{ turns = 1, held = ["left"], pressed = ["left"] }]

["R-battle-first"]
battle = [{ turns = 2, held = [], pressed = [] }]

["R-battle-hold"]
battle = [
    { turns = 90, held = [], pressed = [] },
    { turns = 3, held = ["fire"], pressed = ["fire"] },
]

["R-battle-partial"]
battle = [
    { turns = 98, held = [], pressed = [] },
    { turns = 5, held = ["fire"], pressed = ["fire"] },
]

["R-battle-paused"]
battle = [
    { turns = 99, held = [], pressed = [] },
    { turns = 4, held = ["fire"], pressed = ["fire"] },
]

["R-battle-before-pad"]
battle = [
    { turns = 120, held = [], pressed = [] },
    { turns = 10, held = ["fire"], pressed = ["fire"] },
]

["R-battle-refire"]
battle = [
    { turns = 129, held = [], pressed = [] },
    { turns = 2, held = ["fire"], pressed = ["fire"] },
    { turns = 2, held = ["fire"], pressed = ["fire"] },
]

["R-battle-jump"]
battle = [
    { turns = 257, held = [], pressed = [] },
    { turns = 2, held = ["left"], pressed = ["left"] },
    { turns = 2, held = ["jump", "left"], pressed = ["jump"] },
]

["R-battle-lock"]
battle = [
    { turns = 390, held = [], pressed = [] },
    { turns = 2, held = ["fire"], pressed = ["fire"] },
]

["R-approach-keeps-left"]
approach = [
    { turns = 90, held = ["left"], pressed = ["left"] },
    { turns = 1, held = ["left"], pressed = ["left"] },
]

["R-approach-outside-line"]
approach = [{ turns = 91, held = ["left"], pressed = ["left"] }]

["R-approach-reaches-baby"]
approach = [{ turns = 92, held = ["left"], pressed = ["left"] }]
watch = [
    { turns = 2, held = [], pressed = [] },
    { turns = 1, held = ["left"], pressed = ["left"] },
]

["R-watch-aim"]
watch = [
    { turns = 300, held = [], pressed = [] },
    { turns = 2, held = ["aim_up"], pressed = ["aim_up"] },
    { turns = 1, held = ["left"], pressed = ["left"] },
]

["R-watch-keeps-left"]
watch = [
    { turns = 711, held = [], pressed = [] },
    { turns = 1, held = ["left"], pressed = ["left"] },
]

["R-discovery-release"]
watch = [
    { turns = 1, held = [], pressed = [] },
    { turns = 711, held = ["left"], pressed = ["left"] },
]
"#;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    source: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    before: StateRecord,
    input: InputRecord,
    after: StateRecord,
    output: OutputRecord,
    content: Option<ContentRecord>,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
enum PhaseName {
    Off,
    Battle,
    Approach,
    Watch,
    Locked,
    Ended,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StateRecord {
    phase: PhaseName,
    progress: Option<u32>,
    last: Option<SampleRecord>,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum ActionName {
    Left,
    Jump,
    Fire,
    AimUp,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SampleRecord {
    held: Vec<ActionName>,
    pressed: Vec<ActionName>,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum StartName {
    Battle,
    Approach,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InputRecord {
    actor_turn: ActorTurn,
    start: Option<StartName>,
    x: Option<u16>,
    crossfade: Option<u16>,
}

#[derive(Clone, Copy, Deserialize)]
enum ActorTurn {
    Ran,
    Held,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum HandoffName {
    StartBattle,
    StartDiscovery,
    StandLeft,
    Release,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OutputRecord {
    handoffs: Vec<HandoffName>,
    pad: Option<SampleRecord>,
    previous: Option<SampleRecord>,
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct ContentRecord {
    battle: Option<Vec<HoldRecord>>,
    approach: Option<Vec<HoldRecord>>,
    watch: Option<Vec<HoldRecord>>,
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct HoldRecord {
    turns: u16,
    held: Vec<ActionName>,
    pressed: Vec<ActionName>,
}

const fn action(name: ActionName) -> PadAction {
    match name {
        ActionName::Left => PadAction::Left,
        ActionName::Jump => PadAction::Jump,
        ActionName::Fire => PadAction::Fire,
        ActionName::AimUp => PadAction::AimUp,
    }
}

fn set(names: &[ActionName]) -> Set<PadAction> {
    names.iter().map(|&name| action(name)).collect()
}

fn sample(record: &SampleRecord) -> PadSample {
    PadSample {
        held: set(&record.held),
        pressed: set(&record.pressed),
    }
}

const fn handoff(name: HandoffName) -> Handoff {
    match name {
        HandoffName::StartBattle => Handoff::StartBattle,
        HandoffName::StartDiscovery => Handoff::StartDiscovery,
        HandoffName::StandLeft => Handoff::StandLeft,
        HandoffName::Release => Handoff::Release,
    }
}

fn phase(id: &str, record: &StateRecord) -> ScenePhase {
    let place = || {
        let Some(progress) = record.progress else {
            panic!("{id}: no progress");
        };
        let Some(last) = record.last.as_ref() else {
            panic!("{id}: no last pad");
        };
        TimelinePlace {
            progress: TimelineProgress(progress),
            last: sample(last),
        }
    };
    match record.phase {
        PhaseName::Off => ScenePhase::Off,
        PhaseName::Battle => ScenePhase::Battle(place()),
        PhaseName::Approach => ScenePhase::Approach(place()),
        PhaseName::Watch => ScenePhase::Watch(place()),
        PhaseName::Locked => ScenePhase::BattleLocked,
        PhaseName::Ended => ScenePhase::Released,
    }
}

fn timeline(id: &str, holds: &[HoldRecord]) -> Vec<PadHold> {
    holds
        .iter()
        .map(|hold| {
            let Ok(turns) = hold.turns.try_into() else {
                panic!("{id}: a hold lasts at least one turn");
            };
            PadHold {
                turns,
                sample: PadSample {
                    held: set(&hold.held),
                    pressed: set(&hold.pressed),
                },
            }
        })
        .collect()
}

fn scene_pad(vector: &Vector, invented: &HashMap<String, ContentRecord>) -> ScenePad {
    let fallback = &invented["default"];
    let invented_own = invented.get(&vector.id);
    let chosen = vector.content.as_ref().or(invented_own);
    let pick = |own: Option<&Vec<HoldRecord>>, standard: &Option<Vec<HoldRecord>>| {
        let Some(holds) = own.or(standard.as_ref()) else {
            panic!("the default invents every timeline");
        };
        timeline(&vector.id, holds)
    };
    ScenePad {
        battle: pick(chosen.and_then(|c| c.battle.as_ref()), &fallback.battle),
        approach: pick(chosen.and_then(|c| c.approach.as_ref()), &fallback.approach),
        watch: pick(chosen.and_then(|c| c.watch.as_ref()), &fallback.watch),
    }
}

fn vectors() -> vector_file::NonEmpty<Vector> {
    vector_file::load_vectors("screens-playback").expect("the vector file reads")
}

fn invented() -> HashMap<String, ContentRecord> {
    toml::from_str(INVENTED).expect("the invented holds read")
}

const fn in_timeline(phase: PhaseName) -> bool {
    matches!(
        phase,
        PhaseName::Battle | PhaseName::Approach | PhaseName::Watch
    )
}

fn readings(vector: &Vector, start: Option<SceneStart>) -> Option<TurnReadings> {
    if matches!(vector.input.actor_turn, ActorTurn::Held) {
        return None;
    }
    let phase = match start {
        Some(SceneStart::Battle) => PhaseName::Battle,
        Some(SceneStart::Discovery) => PhaseName::Approach,
        None => vector.before.phase,
    };
    let x = match (phase, vector.input.x) {
        (PhaseName::Approach, None) => panic!("{}: approach requires x", vector.id),
        (_, x) => x.unwrap_or_default(),
    };
    let crossfade = match (phase, vector.input.crossfade) {
        (PhaseName::Watch, None) => panic!("{}: watch requires crossfade", vector.id),
        (_, crossfade) => crossfade.unwrap_or_default(),
    };
    Some(TurnReadings {
        samus_x: WholeX(x),
        crossfade: CrossfadeCount(crossfade),
    })
}

fn run(vector: &Vector, invented: &HashMap<String, ContentRecord>) -> Vec<String> {
    let id = &vector.id;
    let scene_pad = scene_pad(vector, invented);
    let mut state = phase(id, &vector.before);
    let start = vector.input.start.map(|start| match start {
        StartName::Battle => SceneStart::Battle,
        StartName::Approach => SceneStart::Discovery,
    });
    let actor_turn = readings(vector, start);
    let before = state;
    let report = play_turn(&mut state, &scene_pad, start, actor_turn);
    if let Some(readings) = actor_turn {
        let alternate = TurnReadings {
            samus_x: WholeX(vector.input.x.unwrap_or(u16::MAX)),
            crossfade: CrossfadeCount(vector.input.crossfade.unwrap_or(u16::MAX)),
        };
        if alternate != readings {
            let mut from_same_place = before;
            let again = play_turn(&mut from_same_place, &scene_pad, start, Some(alternate));
            assert_eq!(again, report, "{id}: output depends on an absent reading");
            assert_eq!(
                from_same_place, state,
                "{id}: phase depends on an absent reading"
            );
        }
    }

    let mut failures = Vec::new();
    let after = phase(id, &vector.after);
    if state != after {
        failures.push(format!("after {state:?}, expected {after:?}"));
    }
    let handoffs: Vec<Handoff> = vector.output.handoffs.iter().map(|&h| handoff(h)).collect();
    if report.handoffs != handoffs {
        failures.push(format!(
            "handoffs {:?}, expected {handoffs:?}",
            report.handoffs
        ));
    }
    let pad = match (&vector.output.pad, &vector.output.previous) {
        (Some(current), Some(previous)) => Some(DemoPad {
            current: sample(current),
            previous: sample(previous),
        }),
        (None, None) => None,
        _ => panic!("{id}: pad and previous come together"),
    };
    if report.pad != pad {
        failures.push(format!("pad {:?}, expected {pad:?}", report.pad));
    }
    failures
}

#[test]
fn every_vector_passes() {
    let invented = invented();
    let _ = vector_file::check_cases(
        vectors()
            .iter()
            .map(|vector| vector_file::case_result(&vector.id, &run(vector, &invented))),
    )
    .expect("every vector case passes");
}

#[test]
fn only_battle_locked_enters_with_locked_controls() {
    let start = TimelinePlace::at_start();
    let unlocked = [
        ScenePhase::Off,
        ScenePhase::Battle(start),
        ScenePhase::Approach(start),
        ScenePhase::Watch(start),
        ScenePhase::Released,
    ];
    for phase in unlocked {
        assert_eq!(phase.entry_lock(), EntryLock::Unlocked, "{phase:?}");
    }
    assert_eq!(ScenePhase::BattleLocked.entry_lock(), EntryLock::Locked);
}

#[test]
fn every_recorded_timeline_snapshot_has_invented_holds() {
    let invented = invented();
    let vectors = vectors();
    for vector in &vectors {
        let recorded = vector.source != "constructed";
        if recorded {
            assert!(vector.content.is_none(), "{}: recorded content", vector.id);
            assert_eq!(
                in_timeline(vector.before.phase),
                invented.contains_key(&vector.id),
                "{}: invented holds exactly where the snapshot reads a timeline",
                vector.id
            );
        } else {
            assert!(vector.content.is_some(), "{}: no own holds", vector.id);
            assert!(!invented.contains_key(&vector.id), "{}", vector.id);
        }
    }
    for id in invented.keys() {
        assert!(
            id == "default" || vectors.iter().any(|v| &v.id == id),
            "{id}: invented holds for no vector"
        );
    }
}

fn check_content(id: &str, scene_pad: &ScenePad) {
    let timelines = [&scene_pad.battle, &scene_pad.approach, &scene_pad.watch];
    for timeline in timelines {
        assert!(!timeline.is_empty(), "{id}: an empty timeline");
        for hold in timeline {
            let pressed_held = hold
                .sample
                .pressed
                .members()
                .all(|action| hold.sample.held.contains(action));
            assert!(pressed_held, "{id}: a fresh press not held");
        }
    }
    for discovery in [&scene_pad.approach, &scene_pad.watch] {
        let last = discovery.last().map(|hold| hold.sample.held);
        assert_eq!(
            last,
            Some(PadSample::walking_left().held),
            "{id}: a discovery timeline not ending on Left"
        );
    }
}

#[test]
fn every_before_state_lies_in_valid_content() {
    let invented = invented();
    for vector in vectors() {
        let scene_pad = scene_pad(&vector, &invented);
        check_content(&vector.id, &scene_pad);
        assert!(
            scene_pad.accepts_phase(phase(&vector.id, &vector.before)),
            "{}: invalid phase",
            vector.id
        );
    }
}

#[test]
fn the_state_saves_and_restores() {
    #[derive(serde::Serialize, Deserialize, PartialEq, Debug)]
    struct Saved {
        phase: ScenePhase,
    }
    for vector in vectors() {
        let saved = Saved {
            phase: phase(&vector.id, &vector.before),
        };
        let text = toml::to_string(&saved).expect("the state writes");
        let restored: Saved = toml::from_str(&text).expect("the state reads");
        assert_eq!(restored, saved, "{}", vector.id);
    }
}
