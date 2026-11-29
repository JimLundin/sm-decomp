//! Every vector of the spec's vector file, run through the model.

#![cfg(test)]

use std::collections::HashMap;
use std::fmt::Debug;

use enum_map::EnumMap;
use samus_intro_entry::catalogue::CATALOGUE;
use samus_intro_entry::{IntroEntryState, IntroInput, Rules, receive};
use toml::{Table, Value};
use types::intro_entry::{
    ControlMapChoice, Creation, EquipmentChange, IntroFile, Presence, Supplies,
};
use types::options::Settings;
use types::save_files::{Ammunition, Binding, Control, ControlBindings, SelectedWeapon, Supply};
use types::{Checked, ControllerButton, Facing, Fixed, Parts, Position};

/// The top-level keys a vector may hold.
const VECTOR_KEYS: [&str; 11] = [
    "id",
    "entries",
    "source",
    "row",
    "cut",
    "continues",
    "event",
    "input",
    "before",
    "after",
    "rules",
];

/// The order the vectors list a control map in.
const MAP_ORDER: [Control; 7] = [
    Control::Shoot,
    Control::Jump,
    Control::Run,
    Control::ItemCancel,
    Control::ItemSelect,
    Control::AimDown,
    Control::AimUp,
];

fn vectors() -> Vec<Table> {
    let text = vector_file::read("samus-intro-entry").unwrap();
    let mut file: Table = toml::from_str(&text).unwrap();
    let Some(Value::Array(list)) = file.remove("vector") else {
        panic!("no vectors");
    };
    list.into_iter()
        .map(|v| {
            let Value::Table(t) = v else {
                panic!("not a vector: {v}");
            };
            t
        })
        .collect()
}

// Reading values.

fn int(v: &Value) -> u16 {
    u16::try_from(v.as_integer().unwrap()).unwrap()
}

fn list(v: &Value) -> &[Value] {
    v.as_array().unwrap()
}

fn ints(v: &Value) -> Vec<u16> {
    list(v).iter().map(int).collect()
}

fn text(v: &Value) -> &str {
    v.as_str().unwrap()
}

fn num(n: u16) -> Value {
    Value::Integer(i64::from(n))
}

fn word(s: &str) -> Value {
    Value::String(s.to_owned())
}

fn nums(ns: impl IntoIterator<Item = u16>) -> Value {
    Value::Array(ns.into_iter().map(num).collect())
}

/// A button as the vector file names it, read through the shared button's name.
fn button(v: &Value) -> Binding {
    Binding::Button(ControllerButton::from_name(v.as_str().unwrap()).unwrap())
}

fn map(v: &Value) -> ControlBindings {
    let buttons = list(v);
    assert_eq!(buttons.len(), MAP_ORDER.len(), "a map lists seven buttons");
    EnumMap::from_fn(|control| {
        let place = MAP_ORDER.iter().position(|c| *c == control).unwrap();
        button(&buttons[place])
    })
}

/// The way she faces, as the vectors name it.
fn facing_name(f: Facing) -> &'static str {
    match f {
        Facing::Screen => "Front",
        Facing::Left | Facing::Right => "other",
    }
}

fn split(f: Fixed) -> [u16; 2] {
    f.words().into()
}

fn position_value(p: Position) -> Value {
    let [x, xf] = split(p.x);
    let [y, yf] = split(p.y);
    nums([x, xf, y, yf])
}

fn selection_name(s: SelectedWeapon) -> &'static str {
    match s {
        SelectedWeapon::Nothing => "None",
        SelectedWeapon::Missiles => "Missiles",
        SelectedWeapon::SuperMissiles
        | SelectedWeapon::PowerBombs
        | SelectedWeapon::GrappleBeam
        | SelectedWeapon::XRayScope
        | SelectedWeapon::Unrecognized(_) => "other",
    }
}

/// Super missiles, power bombs and reserves, each count then capacity.
fn others(supplies: &Supplies) -> Value {
    let s = supplies.ammunition[Ammunition::SuperMissiles];
    let p = supplies.ammunition[Ammunition::PowerBombs];
    let r = supplies.reserves;
    nums([
        s.current, s.maximum, p.current, p.maximum, r.current, r.maximum,
    ])
}

fn set_others(supplies: &mut Supplies, v: &Value) {
    let n = ints(v);
    let pairs: Vec<Supply> = n
        .chunks(2)
        .map(|pair| Supply {
            current: pair[0],
            maximum: pair[1],
        })
        .collect();
    supplies.ammunition[Ammunition::SuperMissiles] = pairs[0];
    supplies.ammunition[Ammunition::PowerBombs] = pairs[1];
    supplies.reserves = pairs[2];
}

// The file and the changes.

fn file(v: &Value) -> IntroFile {
    let f = v.as_table().unwrap();
    let mut supplies = Supplies {
        energy_capacity: int(&f["energy_capacity"]),
        ammunition: EnumMap::default().map(|_, ()| Supply {
            current: 0,
            maximum: 0,
        }),
        reserves: Supply {
            current: 0,
            maximum: 0,
        },
    };
    supplies.ammunition[Ammunition::Missiles] = Supply {
        current: int(&f["missiles"]),
        maximum: int(&f["missile_capacity"]),
    };
    set_others(&mut supplies, &f["other_supplies"]);
    let known = [
        "energy",
        "energy_capacity",
        "missiles",
        "missile_capacity",
        "other_supplies",
        "bindings",
        "moonwalk",
    ];
    assert!(f.keys().all(|k| known.contains(&k.as_str())), "{f:?}");
    IntroFile {
        energy: int(&f["energy"]),
        supplies,
        controls: map(&f["bindings"]),
        settings: Settings {
            moonwalk: f["moonwalk"].as_bool().unwrap(),
            ..Settings::default()
        },
    }
}

fn change(v: &Value) -> EquipmentChange {
    let c = v.as_table().unwrap();
    assert_eq!(c.len(), 3, "{c:?}");
    EquipmentChange {
        missiles: Supply {
            current: int(&c["missiles"]),
            maximum: int(&c["missile_capacity"]),
        },
        map: match text(&c["map"]) {
            "default" => ControlMapChoice::Default,
            "players" => ControlMapChoice::PlayersOwn,
            other => panic!("unknown map {other}"),
        },
    }
}

fn rules(vector: &Table) -> Rules {
    let mut rules = Rules::reference();
    if let Some(Value::Table(overrides)) = vector.get("rules") {
        for (key, value) in overrides {
            assert_eq!(key, "default_map", "unknown rule {key}");
            rules.default_map = map(value);
        }
    }
    rules
}

/// A file of nothing, before any vector sets its parts.
fn blank_state() -> IntroEntryState {
    let blank = file(&Value::Table(
        toml::from_str(
            "energy = 0\nenergy_capacity = 0\nmissiles = 0\nmissile_capacity = 0\n\
             other_supplies = [0, 0, 0, 0, 0, 0]\n\
             bindings = [\"X\", \"A\", \"B\", \"Y\", \"Select\", \"L\", \"R\"]\nmoonwalk = false",
        )
        .unwrap(),
    ));
    let mut state = IntroEntryState {
        supplies: blank.supplies,
        settings: blank.settings,
        controls: blank.controls,
        samus: Presence::Waiting {
            energy: blank.energy,
        },
    };
    let creation = receive(&mut state, &Rules::reference(), IntroInput::File(blank));
    assert_eq!(creation, None, "a file creates nothing");
    state
}

// Each key of a vector's before and after.

fn waiting_energy(state: &mut IntroEntryState) -> &mut u16 {
    match &mut state.samus {
        Presence::Waiting { energy } => energy,
        Presence::Created { .. } => panic!("her energy isn't this domain's once she exists"),
    }
}

fn players_map(state: &mut IntroEntryState) -> &mut ControlBindings {
    match &mut state.samus {
        Presence::Created { players_map } => players_map,
        Presence::Waiting { .. } => panic!("no player's map is kept while she waits"),
    }
}

fn read(state: &mut IntroEntryState, key: &str) -> Value {
    let missiles = state.supplies.ammunition[Ammunition::Missiles];
    match key {
        "actor_started" => Value::Boolean(matches!(state.samus, Presence::Created { .. })),
        "energy" => num(*waiting_energy(state)),
        "energy_capacity" => num(state.supplies.energy_capacity),
        "missiles" => num(missiles.current),
        "missile_capacity" => num(missiles.maximum),
        "other_supplies" => others(&state.supplies),
        "moonwalk" => Value::Boolean(state.settings.moonwalk),
        other => panic!("unknown key {other}"),
    }
}

fn write(state: &mut IntroEntryState, key: &str, v: &Value) {
    let missiles = &mut state.supplies.ammunition[Ammunition::Missiles];
    match key {
        "actor_started" => {}
        "energy" => *waiting_energy(state) = int(v),
        "energy_capacity" => state.supplies.energy_capacity = int(v),
        "missiles" => missiles.current = int(v),
        "missile_capacity" => missiles.maximum = int(v),
        "other_supplies" => set_others(&mut state.supplies, v),
        "bindings" => state.controls = map(v),
        "saved_bindings" => *players_map(state) = map(v),
        "moonwalk" => state.settings.moonwalk = v.as_bool().unwrap(),
        other => panic!("unknown or unsettable key {other}"),
    }
}

/// Her creation as the vectors write it, or "none".
fn creation_value(creation: Option<Creation>) -> Value {
    let Some(c) = creation else {
        return word("none");
    };
    let mut table = Table::new();
    table.insert("centre".into(), position_value(Creation::CENTRE));
    table.insert("pose".into(), word(facing_name(Creation::FACING)));
    table.insert("energy".into(), num(c.energy));
    table.insert(
        "selection".into(),
        word(selection_name(Creation::SELECTION)),
    );
    table.insert(
        "radius".into(),
        nums([Creation::RADIUS.x.0, Creation::RADIUS.y.0]),
    );
    Value::Table(table)
}

/// Sets whether she exists first, then each part the vector gives. A created Samus keeps
/// the map in use as the player's until the vector names another.
fn restore(state: &mut IntroEntryState, before: &Table) {
    match before.get("actor_started").and_then(Value::as_bool) {
        Some(true) => {
            state.samus = Presence::Created {
                players_map: state.controls,
            };
        }
        Some(false) => state.samus = Presence::Waiting { energy: 0 },
        None => {}
    }
    for (key, value) in before {
        write(state, key, value);
    }
}

fn run(vector: &Table, start: IntroEntryState) -> (IntroEntryState, Option<Creation>) {
    let mut state = start;
    if let Some(Value::Table(before)) = vector.get("before") {
        restore(&mut state, before);
    }
    let rules = rules(vector);
    let input = vector.get("input");
    let creation = match text(&vector["event"]) {
        "file" => receive(
            &mut state,
            &rules,
            IntroInput::File(file(&input.unwrap()["file"])),
        ),
        "lend" | "return" => receive(
            &mut state,
            &rules,
            IntroInput::Change(change(input.unwrap())),
        ),
        "hold" => {
            assert!(input.is_none(), "a hold has no input");
            None
        }
        other => panic!("unknown event {other}"),
    };
    (state, creation)
}

/// What differs between an expected value and the model's, if anything.
fn differ<T: PartialEq + Debug>(expected: &T, actual: &T) -> Option<String> {
    (expected != actual).then(|| format!("expected {expected:?}, got {actual:?}"))
}

/// Control maps are compared as maps; every other key as the vector writes it.
fn mismatches(
    state: &mut IntroEntryState,
    creation: Option<Creation>,
    after: &Table,
) -> Vec<String> {
    after
        .iter()
        .filter_map(|(key, expected)| {
            let found = match key.as_str() {
                "bindings" => differ(&map(expected), &state.controls),
                "saved_bindings" => differ(&map(expected), players_map(state)),
                "created" => differ(expected, &creation_value(creation)),
                _ => differ(expected, &read(state, key)),
            };
            found.map(|m| format!("{key}: {m}"))
        })
        .collect()
}

#[test]
fn every_vector_passes() {
    let mut results: HashMap<String, IntroEntryState> = HashMap::new();
    let mut failures = Vec::new();
    for vector in vectors() {
        assert!(
            vector.keys().all(|k| VECTOR_KEYS.contains(&k.as_str())),
            "unknown vector key in {vector:?}"
        );
        let id = text(&vector["id"]).to_owned();
        let start = vector
            .get("continues")
            .map_or_else(blank_state, |c| results[text(c)]);
        let (mut state, creation) = run(&vector, start);
        let after = vector["after"].as_table().unwrap();
        failures.extend(
            mismatches(&mut state, creation, after)
                .into_iter()
                .map(|m| format!("{id}: {m}")),
        );
        results.insert(id, state);
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn every_behaviour_is_exercised_by_a_vector() {
    let named: Vec<String> = vectors()
        .iter()
        .flat_map(|v| list(&v["entries"]).iter().map(|e| text(e).to_owned()))
        .collect();
    for behaviour in CATALOGUE.iter().filter(|b| b.checked == Checked::ByVectors) {
        let id = format!("{:?}", behaviour.id);
        assert!(named.contains(&id), "{id} has no vector");
    }
    for entry in &named {
        assert!(
            CATALOGUE.iter().any(|b| format!("{:?}", b.id) == *entry),
            "{entry} has no catalogue entry"
        );
    }
}

#[test]
fn the_catalogue_holds_each_entry_once() {
    for behaviour in CATALOGUE {
        let id = behaviour.id;
        assert_eq!(CATALOGUE.iter().filter(|b| b.id == id).count(), 1, "{id:?}");
    }
}

#[test]
fn the_state_round_trips_through_serde() {
    let mut state = blank_state();
    let lend = EquipmentChange {
        missiles: Supply {
            current: 0,
            maximum: 0,
        },
        map: ControlMapChoice::Default,
    };
    let creation = receive(&mut state, &Rules::reference(), IntroInput::Change(lend));
    assert!(creation.is_some(), "the lend creates her");
    let text = toml::to_string(&state).unwrap();
    let back: IntroEntryState = toml::from_str(&text).unwrap();
    assert_eq!(back, state);
}
