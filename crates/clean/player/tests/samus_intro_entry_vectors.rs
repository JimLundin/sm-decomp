#![cfg(test)]

use core::num::Wrapping;
use std::collections::HashMap;
use std::fmt::Debug;

use enum_map::EnumMap;
use player::intro_entry::state::{
    ControlMapChoice, Creation, EquipmentChange, IntroFile, Presence, Supplies,
};
use player::intro_entry::{IntroEntryRules, IntroEntryState, IntroInput, receive};
use serde::Deserialize;
use types::options::{Settings, SpecialSetting};
use types::save_files::{Binding, Control, ControlBindings};
use types::supplies::{Ammo, Selectable, Stock};
use types::{ControllerButton, Facing, Fixed, Pair, Parts, Position};

type ControlMapNames = [String; 7];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    #[serde(rename = "source")]
    _source: String,
    #[serde(rename = "row")]
    _row: Option<String>,
    #[serde(rename = "cut")]
    _cut: Option<u32>,
    continues: Option<String>,
    event: Event,
    input: Option<Input>,
    #[serde(default)]
    before: StateFields,
    after: StateFields,
    #[serde(default)]
    rules: RuleOverrides,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Event {
    File,
    Lend,
    Return,
    Hold,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Input {
    File(FileInput),
    Change(ChangeRecord),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileInput {
    file: FileRecord,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileRecord {
    energy: u16,
    energy_capacity: u16,
    missiles: u16,
    missile_capacity: u16,
    other_supplies: [u16; 6],
    bindings: ControlMapNames,
    moonwalk: SpecialSetting,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ChangeRecord {
    missiles: u16,
    missile_capacity: u16,
    map: MapName,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum MapName {
    Default,
    Players,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum ActorPresence {
    Waiting,
    Created,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct RuleOverrides {
    default_map: Option<ControlMapNames>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct StateFields {
    actor_started: Option<ActorPresence>,
    energy: Option<u16>,
    energy_capacity: Option<u16>,
    missiles: Option<u16>,
    missile_capacity: Option<u16>,
    other_supplies: Option<[u16; 6]>,
    bindings: Option<ControlMapNames>,
    saved_bindings: Option<ControlMapNames>,
    moonwalk: Option<SpecialSetting>,
    created: Option<Created>,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(untagged)]
enum Created {
    Nothing(NoneWord),
    Made(CreatedRecord),
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum NoneWord {
    None,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct CreatedRecord {
    centre: [u16; 4],
    pose: String,
    energy: u16,
    selection: String,
    radius: [u16; 2],
}

fn vectors() -> vector_file::NonEmpty<Vector> {
    vector_file::load_vectors("samus-intro-entry").expect("the vector file reads")
}

fn map(buttons: &ControlMapNames) -> ControlBindings {
    let [shoot, jump, run, item_cancel, item_select, aim_down, aim_up] = buttons;
    EnumMap::from_fn(|control| {
        let name = match control {
            Control::Shoot => shoot,
            Control::Jump => jump,
            Control::Run => run,
            Control::ItemCancel => item_cancel,
            Control::ItemSelect => item_select,
            Control::AimDown => aim_down,
            Control::AimUp => aim_up,
        };
        Binding::Button(ControllerButton::from_name(name).unwrap())
    })
}

fn split(f: Fixed) -> [u16; 2] {
    let types::FixedWords { pixel, sub } = f.words();
    [pixel, sub]
}

fn position_words(p: Position) -> [u16; 4] {
    let [x, xf] = split(p.x);
    let [y, yf] = split(p.y);
    [x, xf, y, yf]
}

fn others(supplies: &Supplies) -> [u16; 6] {
    let s = supplies.ammunition[Ammo::SuperMissiles];
    let p = supplies.ammunition[Ammo::PowerBombs];
    let r = supplies.reserves;
    [
        s.count, s.capacity, p.count, p.capacity, r.count, r.capacity,
    ]
}

const fn stock([count, capacity]: [u16; 2]) -> Stock {
    Stock { count, capacity }
}

fn authored_supplies(energy_capacity: u16, missiles: Stock, others: [u16; 6]) -> Supplies {
    let [s, sc, p, pc, r, rc] = others;
    Supplies {
        energy_capacity,
        ammunition: EnumMap::default().map(|ammo, ()| match ammo {
            Ammo::Missiles => missiles,
            Ammo::SuperMissiles => stock([s, sc]),
            Ammo::PowerBombs => stock([p, pc]),
        }),
        reserves: stock([r, rc]),
    }
}

fn file(f: &FileRecord) -> IntroFile {
    let supplies = authored_supplies(
        f.energy_capacity,
        stock([f.missiles, f.missile_capacity]),
        f.other_supplies,
    );
    IntroFile {
        energy: f.energy,
        supplies,
        controls: map(&f.bindings),
        settings: Settings {
            moonwalk: f.moonwalk,
            ..Settings::default()
        },
    }
}

const fn change(c: &ChangeRecord) -> EquipmentChange {
    EquipmentChange {
        missiles: stock([c.missiles, c.missile_capacity]),
        map: match c.map {
            MapName::Default => ControlMapChoice::Default,
            MapName::Players => ControlMapChoice::PlayersOwn,
        },
    }
}

fn rules(vector: &Vector) -> IntroEntryRules {
    let reference = IntroEntryRules::reference();
    IntroEntryRules {
        default_map: match &vector.rules.default_map {
            Some(default_map) => map(default_map),
            None => reference.default_map,
        },
    }
}

fn continued_state(vector: &Vector, results: &HashMap<String, IntroEntryState>) -> IntroEntryState {
    let Some(continued) = &vector.continues else {
        return blank_state();
    };
    results
        .get(continued)
        .copied()
        .expect("the continued vector ran earlier")
}

fn blank_state() -> IntroEntryState {
    let blank = file(&FileRecord {
        energy: 0,
        energy_capacity: 0,
        missiles: 0,
        missile_capacity: 0,
        other_supplies: [0; 6],
        bindings: ["X", "A", "B", "Y", "Select", "L", "R"].map(str::to_owned),
        moonwalk: SpecialSetting::Off,
    });
    let mut state = IntroEntryState {
        supplies: blank.supplies,
        settings: blank.settings,
        controls: blank.controls,
        samus: Presence::Waiting {
            energy: blank.energy,
        },
    };
    let creation = receive(
        &mut state,
        &IntroEntryRules::reference(),
        IntroInput::File(blank),
    );
    assert_eq!(creation, None, "a file creates nothing");
    state
}

fn waiting_energy(samus: Presence) -> u16 {
    match samus {
        Presence::Waiting { energy } => Some(energy),
        Presence::Created { .. } => None,
    }
    .expect("her energy isn't this domain's once she exists")
}

fn players_map(samus: Presence) -> ControlBindings {
    match samus {
        Presence::Created { players_map } => Some(players_map),
        Presence::Waiting { .. } => None,
    }
    .expect("no player's map is kept while she waits")
}

fn creation_value(creation: Option<Creation>) -> Created {
    let Pair {
        x: Wrapping(radius_x),
        y: Wrapping(radius_y),
    } = Creation::RADIUS;
    match creation {
        None => Created::Nothing(NoneWord::None),
        Some(created) => Created::Made(CreatedRecord {
            centre: position_words(Creation::CENTRE),
            pose: match Creation::FACING {
                Facing::Screen => "Front",
                Facing::Left | Facing::Right => "other",
            }
            .to_owned(),
            energy: created.energy,
            selection: match Creation::SELECTION {
                None => "None",
                Some(Selectable::Ammo(Ammo::Missiles)) => "Missiles",
                Some(
                    Selectable::Ammo(Ammo::SuperMissiles | Ammo::PowerBombs)
                    | Selectable::GrappleBeam
                    | Selectable::XRayScope,
                ) => "other",
            }
            .to_owned(),
            radius: [radius_x, radius_y],
        }),
    }
}

fn restored_presence(base: IntroEntryState, before: &StateFields) -> Presence {
    let presence = match before.actor_started {
        Some(ActorPresence::Created) => Presence::Created {
            players_map: base.controls,
        },
        Some(ActorPresence::Waiting) => Presence::Waiting { energy: 0 },
        None => base.samus,
    };
    match before.energy {
        Some(energy) => {
            let _ = waiting_energy(presence);
            Presence::Waiting { energy }
        }
        None => presence,
    }
}

fn restored_supplies(base: Supplies, before: &StateFields) -> Supplies {
    let Supplies {
        energy_capacity,
        ammunition,
        ..
    } = base;
    let Stock { count, capacity } = ammunition[Ammo::Missiles];
    let missiles = Stock {
        count: before.missiles.unwrap_or(count),
        capacity: before.missile_capacity.unwrap_or(capacity),
    };
    let capacity_after = before.energy_capacity.unwrap_or(energy_capacity);
    match before.other_supplies {
        Some(others) => authored_supplies(capacity_after, missiles, others),
        None => Supplies {
            energy_capacity: capacity_after,
            ammunition: ammunition.map(|ammo, stock| match ammo {
                Ammo::Missiles => missiles,
                Ammo::SuperMissiles | Ammo::PowerBombs => stock,
            }),
            ..base
        },
    }
}

fn restored(base: IntroEntryState, before: &StateFields) -> IntroEntryState {
    assert_eq!(before.created, None, "a creation is not State to set");
    let presence = restored_presence(base, before);
    let supplies = restored_supplies(base.supplies, before);
    let controls = match &before.bindings {
        Some(bindings) => map(bindings),
        None => base.controls,
    };
    let samus = match &before.saved_bindings {
        Some(saved) => {
            let saved_map = map(saved);
            let _ = players_map(presence);
            Presence::Created {
                players_map: saved_map,
            }
        }
        None => presence,
    };
    let settings = base.settings;
    let Settings { moonwalk, .. } = settings;
    IntroEntryState {
        supplies,
        controls,
        samus,
        settings: Settings {
            moonwalk: before.moonwalk.unwrap_or(moonwalk),
            ..settings
        },
    }
}

struct EntryResult {
    state: IntroEntryState,
    creation: Option<Creation>,
}

fn run(vector: &Vector, start: IntroEntryState) -> EntryResult {
    let mut state = restored(start, &vector.before);
    let rules = rules(vector);
    let fitting = match (vector.event, &vector.input) {
        (Event::File, Some(Input::File(input))) => Some(receive(
            &mut state,
            &rules,
            IntroInput::File(file(&input.file)),
        )),
        (Event::Lend | Event::Return, Some(Input::Change(input))) => Some(receive(
            &mut state,
            &rules,
            IntroInput::Change(change(input)),
        )),
        (Event::Hold, None) => Some(None),
        _ => None,
    };
    assert_ne!(
        fitting, None,
        "{}: the input doesn't fit the event",
        vector.id
    );
    let creation = fitting.unwrap();
    EntryResult { state, creation }
}

fn mismatch<T: PartialEq + Debug>(key: &str, expected: &T, actual: &T) -> Option<String> {
    if expected == actual {
        None
    } else {
        Some(format!("{key}: expected {expected:?}, got {actual:?}"))
    }
}

fn supply_mismatches(supplies: &Supplies, after: &StateFields) -> [Option<String>; 4] {
    let missiles = supplies.ammunition[Ammo::Missiles];
    [
        after
            .energy_capacity
            .as_ref()
            .and_then(|want| mismatch("energy_capacity", want, &supplies.energy_capacity)),
        after
            .missiles
            .as_ref()
            .and_then(|want| mismatch("missiles", want, &missiles.count)),
        after
            .missile_capacity
            .as_ref()
            .and_then(|want| mismatch("missile_capacity", want, &missiles.capacity)),
        after
            .other_supplies
            .as_ref()
            .and_then(|want| mismatch("other_supplies", want, &others(supplies))),
    ]
}

const fn actor_presence(samus: Presence) -> ActorPresence {
    match samus {
        Presence::Waiting { .. } => ActorPresence::Waiting,
        Presence::Created { .. } => ActorPresence::Created,
    }
}

fn mismatches(
    state: &IntroEntryState,
    creation: Option<Creation>,
    after: &StateFields,
) -> Vec<String> {
    let samus = state.samus;
    let started = after
        .actor_started
        .as_ref()
        .and_then(|want| mismatch("actor_started", want, &actor_presence(samus)));
    let supplies = supply_mismatches(&state.supplies, after);
    let entry = [
        after
            .moonwalk
            .as_ref()
            .and_then(|want| mismatch("moonwalk", want, &state.settings.moonwalk)),
        after
            .bindings
            .as_ref()
            .and_then(|want| mismatch("bindings", &map(want), &state.controls)),
        after
            .created
            .as_ref()
            .and_then(|want| mismatch("created", want, &creation_value(creation))),
        after
            .energy
            .as_ref()
            .and_then(|want| mismatch("energy", want, &waiting_energy(samus))),
        after
            .saved_bindings
            .as_ref()
            .and_then(|want| mismatch("saved_bindings", &map(want), &players_map(samus))),
    ];
    std::iter::once(started)
        .chain(supplies)
        .chain(entry)
        .flatten()
        .collect()
}

fn check_vector(
    results: &mut HashMap<String, IntroEntryState>,
    vector: Vector,
) -> Result<(), String> {
    let start = continued_state(&vector, results);
    let EntryResult { state, creation } = run(&vector, start);
    let differences = mismatches(&state, creation, &vector.after);
    let result = vector_file::case_result(&vector.id, &differences);
    let _ = results.insert(vector.id, state);
    result
}

#[test]
fn every_vector_passes() {
    let mut results: HashMap<String, IntroEntryState> = HashMap::new();
    let _ = vector_file::check_cases(
        vectors()
            .into_iter()
            .map(|vector| check_vector(&mut results, vector)),
    )
    .expect("every vector case passes");
}

#[test]
fn the_state_round_trips_through_serde() {
    let mut state = blank_state();
    let lend = EquipmentChange {
        missiles: Stock {
            count: 0,
            capacity: 0,
        },
        map: ControlMapChoice::Default,
    };
    let creation = receive(
        &mut state,
        &IntroEntryRules::reference(),
        IntroInput::Change(lend),
    );
    assert_ne!(creation, None, "the lend creates her");
    let text = toml::to_string(&state).unwrap();
    let back: IntroEntryState = toml::from_str(&text).unwrap();
    assert_eq!(back, state);
}
