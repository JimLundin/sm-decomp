#![cfg(test)]

use core::fmt::Debug;
use std::collections::BTreeMap;

use player::intro_turns::EntryLock;
use scenes::playback::{
    CrossfadeCount, DemoPad, Handoff, PadAction, PadHold, PadSample, ScenePad, ScenePhase,
    SceneStart, TimelinePlace, TimelineProgress, TurnReadings, WholeX,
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
    entries: Vec<String>,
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

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum ActionName {
    Left,
    Jump,
    Fire,
    AimUp,
}

#[derive(Deserialize, PartialEq, Debug)]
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

#[derive(Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct ContentRecord {
    battle: Option<Vec<HoldRecord>>,
    approach: Option<Vec<HoldRecord>>,
    watch: Option<Vec<HoldRecord>>,
}

#[derive(Deserialize, Clone, Debug, PartialEq, Eq)]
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

fn place(id: &str, record: &StateRecord) -> TimelinePlace {
    assert_ne!(record.progress, None, "{id}: no progress");
    let last = record.last.as_ref();
    assert_ne!(last, None, "{id}: no last pad");
    TimelinePlace {
        progress: TimelineProgress(record.progress.expect("no progress")),
        last: sample(last.expect("no last pad")),
    }
}

fn phase(id: &str, record: &StateRecord) -> ScenePhase {
    let place = || place(id, record);
    match record.phase {
        PhaseName::Off => ScenePhase::Off,
        PhaseName::Battle => ScenePhase::Battle(place()),
        PhaseName::Approach => ScenePhase::Approach(place()),
        PhaseName::Watch => ScenePhase::Watch(place()),
        PhaseName::Locked => ScenePhase::BattleLocked,
        PhaseName::Ended => ScenePhase::Released,
    }
}

impl HoldRecord {
    fn hold(&self, id: &str) -> PadHold {
        let turns = core::num::NonZeroU16::new(self.turns);
        assert_ne!(turns, None, "{id}: a hold lasts at least one turn");
        PadHold {
            turns: turns.expect("a hold lasts at least one turn"),
            sample: PadSample {
                held: set(&self.held),
                pressed: set(&self.pressed),
            },
        }
    }
}

fn timeline(id: &str, holds: &[HoldRecord]) -> Vec<PadHold> {
    holds.iter().map(|hold| hold.hold(id)).collect()
}

fn has_valid_before(vector: &Vector, invented: &BTreeMap<String, ContentRecord>) -> bool {
    assert_ne!(vector.entries.len(), 0, "{}: cites no entry", vector.id);
    scene_pad(vector, invented).can_accept_phase(phase(&vector.id, &vector.before))
}

fn scene_pad(vector: &Vector, invented: &BTreeMap<String, ContentRecord>) -> ScenePad {
    let fallback = invented
        .get("default")
        .expect("the invented content names a default");
    let invented_own = invented.get(&vector.id);
    let chosen = vector.content.as_ref().or(invented_own);
    let pick = |own: Option<&Vec<HoldRecord>>, standard: &Option<Vec<HoldRecord>>| {
        let holds = own
            .or(standard.as_ref())
            .expect("the default invents every timeline");
        timeline(&vector.id, holds)
    };
    let content = ScenePad::new(
        pick(chosen.and_then(|c| c.battle.as_ref()), &fallback.battle),
        pick(chosen.and_then(|c| c.approach.as_ref()), &fallback.approach),
        pick(chosen.and_then(|c| c.watch.as_ref()), &fallback.watch),
    );
    assert_eq!(
        content.as_ref().err(),
        None,
        "{}: invalid content",
        vector.id
    );
    content.expect("invalid content")
}

fn vectors() -> vector_file::NonEmpty<Vector> {
    vector_file::load_vectors("screens-playback").expect("the vector file reads")
}

fn invented() -> BTreeMap<String, ContentRecord> {
    toml::from_str(INVENTED).expect("the invented holds read")
}

const fn is_in_timeline(phase: PhaseName) -> bool {
    matches!(
        phase,
        PhaseName::Battle | PhaseName::Approach | PhaseName::Watch
    )
}

fn readings(vector: &Vector, start: Option<SceneStart>) -> Option<TurnReadings> {
    match vector.input.actor_turn {
        ActorTurn::Held => None,
        ActorTurn::Ran => Some(turn_readings(vector, start)),
    }
}

fn turn_readings(vector: &Vector, start: Option<SceneStart>) -> TurnReadings {
    let phase = match start {
        Some(SceneStart::Battle) => PhaseName::Battle,
        Some(SceneStart::Discovery) => PhaseName::Approach,
        None => vector.before.phase,
    };
    match phase {
        PhaseName::Approach => {
            assert_ne!(vector.input.x, None, "{}: approach requires x", vector.id);
        }
        PhaseName::Watch => assert_ne!(
            vector.input.crossfade, None,
            "{}: watch requires crossfade",
            vector.id
        ),
        PhaseName::Off | PhaseName::Battle | PhaseName::Locked | PhaseName::Ended => {}
    }
    let x = vector.input.x.unwrap_or_default();
    let crossfade = vector.input.crossfade.unwrap_or_default();
    TurnReadings {
        samus_x: WholeX(x),
        crossfade: CrossfadeCount(crossfade),
    }
}

fn run(vector: &Vector, invented: &BTreeMap<String, ContentRecord>) -> Vec<String> {
    let id = &vector.id;
    let scene_pad = scene_pad(vector, invented);
    let mut state = phase(id, &vector.before);
    let start = vector.input.start.map(|start| match start {
        StartName::Battle => SceneStart::Battle,
        StartName::Approach => SceneStart::Discovery,
    });
    let actor_turn = readings(vector, start);
    let before = state;
    let report = state.play_turn(&scene_pad, start, actor_turn);
    if let Some(readings) = actor_turn {
        let alternate = TurnReadings {
            samus_x: WholeX(vector.input.x.unwrap_or(u16::MAX)),
            crossfade: CrossfadeCount(vector.input.crossfade.unwrap_or(u16::MAX)),
        };
        if alternate != readings {
            let mut from_same_place = before;
            let again = from_same_place.play_turn(&scene_pad, start, Some(alternate));
            assert_eq!(again, report, "{id}: output depends on an absent reading");
            assert_eq!(
                from_same_place, state,
                "{id}: phase depends on an absent reading"
            );
        }
    }

    let after = phase(id, &vector.after);
    let after_failure = failure("after", &state, &after);
    let handoffs: Vec<Handoff> = vector.output.handoffs.iter().map(|&h| handoff(h)).collect();
    let handoffs_failure = failure("handoffs", &report.handoffs, &handoffs);
    let pad = expected_pad(id, &vector.output);
    let pad_failure = failure("pad", &report.pad, &pad);
    [after_failure, handoffs_failure, pad_failure]
        .into_iter()
        .flatten()
        .collect()
}

fn failure<T: PartialEq + Debug>(name: &str, actual: &T, expected: &T) -> Option<String> {
    if actual == expected {
        None
    } else {
        Some(format!("{name} {actual:?}, expected {expected:?}"))
    }
}

fn expected_pad(id: &str, output: &OutputRecord) -> Option<DemoPad> {
    assert_eq!(
        output.pad.is_none(),
        output.previous.is_none(),
        "{id}: pad and previous come together"
    );
    match (&output.pad, &output.previous) {
        (Some(current), Some(previous)) => Some(DemoPad {
            current: sample(current),
            previous: sample(previous),
        }),
        _ => None,
    }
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
        if vector.source == "constructed" {
            assert_ne!(vector.content, None, "{}: no own holds", vector.id);
            assert_eq!(invented.get(&vector.id), None, "{}", vector.id);
        } else {
            assert_eq!(vector.content, None, "{}: recorded content", vector.id);
            assert_eq!(
                is_in_timeline(vector.before.phase),
                invented.contains_key(&vector.id),
                "{}: invented holds exactly where the snapshot reads a timeline",
                vector.id
            );
        }
    }
    for id in invented.keys().filter(|id| id.as_str() != "default") {
        assert_ne!(
            vectors.iter().position(|v| &v.id == id),
            None,
            "{id}: invented holds for no vector"
        );
    }
}

#[test]
fn every_before_state_lies_in_valid_content() {
    let invented = invented();
    let invalid: Vec<String> = vectors()
        .into_iter()
        .filter(|vector| !has_valid_before(vector, &invented))
        .map(|vector| vector.id)
        .collect();
    assert_eq!(invalid, Vec::<String>::new(), "invalid phase");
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
