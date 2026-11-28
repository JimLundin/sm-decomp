//! Every vector of the spec's vector file, run through the model.

#[cfg(test)]
mod vectors {
    use std::collections::HashMap;

    use samus_intro_entry::catalogue::{BehaviourId, CATALOGUE};
    use samus_intro_entry::{IntroEntryState, IntroInput, Rules, receive};
    use toml::{Table, Value};
    use types::intro_entry::{
        ControlMapChoice, DashMode, EquipmentChange, Footing, GetawayShove, IntroFile, IntroSamus,
        JumpButton, LowEnergyWarning, PadFollowing, Presence, Seating, Supplies,
    };
    use types::options::Settings;
    use types::save_files::{
        Ammunition, Control, ControlBindings, PadButton, SelectedWeapon, Supply,
    };
    use types::{
        Action, Aim, Body, Bounces, Direction, Facing, Fixed, Gun, Legs, Pair, Parts, Pose,
        Position, Side, fixed,
    };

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

    /// The order the vectors list travels in.
    const TRAVEL_ORDER: [Direction; 4] = [
        Direction::Down,
        Direction::Left,
        Direction::Right,
        Direction::Up,
    ];

    /// The poses the vectors name.
    const FRONT: Pose = Pose {
        body: Body::Upright,
        action: Action::Still,
        facing: Facing::Screen,
        aim: Aim::Forward,
        gun: Gun::Stowed,
        legs: Legs::Together,
    };
    const LEFT: Pose = Pose {
        facing: Facing::Left,
        gun: Gun::Drawn,
        ..FRONT
    };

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

    fn button(name: &str) -> PadButton {
        match name {
            "A" => PadButton::A,
            "B" => PadButton::B,
            "X" => PadButton::X,
            "Y" => PadButton::Y,
            "Select" => PadButton::Select,
            "L" => PadButton::L,
            "R" => PadButton::R,
            other => panic!("unknown button {other}"),
        }
    }

    fn button_name(b: PadButton) -> &'static str {
        match b {
            PadButton::A => "A",
            PadButton::B => "B",
            PadButton::X => "X",
            PadButton::Y => "Y",
            PadButton::Select => "Select",
            PadButton::L => "L",
            PadButton::R => "R",
            PadButton::Unrecognized(_) => "unrecognized",
        }
    }

    fn map(v: &Value) -> ControlBindings {
        let buttons = list(v);
        assert_eq!(buttons.len(), MAP_ORDER.len(), "a map lists seven buttons");
        let mut map = Rules::reference().default_map;
        for (control, name) in MAP_ORDER.iter().zip(buttons) {
            map[*control] = button(text(name));
        }
        map
    }

    fn map_value(map: &ControlBindings) -> Value {
        Value::Array(
            MAP_ORDER
                .iter()
                .map(|c| word(button_name(map[*c])))
                .collect(),
        )
    }

    fn pose(name: &str) -> Pose {
        match name {
            "Front" => FRONT,
            "Left" => LEFT,
            other => panic!("unknown pose {other}"),
        }
    }

    fn pose_name(p: Pose) -> &'static str {
        if p == FRONT {
            "Front"
        } else if p == LEFT {
            "Left"
        } else {
            "unnamed"
        }
    }

    fn split(f: Fixed) -> [u16; 2] {
        f.words().into()
    }

    fn joined(parts: &[u16]) -> Fixed {
        fixed(std::num::Wrapping(parts[0]), parts[1])
    }

    fn position(v: &Value) -> Position {
        let p = ints(v);
        Pair {
            x: joined(&p[..2]),
            y: joined(&p[2..]),
        }
    }

    fn position_value(p: Position) -> Value {
        let [x, xf] = split(p.x);
        let [y, yf] = split(p.y);
        nums([x, xf, y, yf])
    }

    const fn side_name(s: Side) -> &'static str {
        match s {
            Side::Left => "Left",
            Side::Right => "Right",
        }
    }

    fn selection(name: &str) -> SelectedWeapon {
        match name {
            "None" => SelectedWeapon::Nothing,
            "Missiles" => SelectedWeapon::Missiles,
            other => panic!("unknown selection {other}"),
        }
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
            ammunition: enum_map::EnumMap::default().map(|_, ()| Supply {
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
            energy: Supply {
                current: int(&f["energy"]),
                maximum: int(&f["energy_capacity"]),
            },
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
            controls: blank.controls,
            settings: blank.settings,
            samus: Presence::Awaited(blank.energy),
        };
        receive(&mut state, &Rules::reference(), IntroInput::File(blank));
        state
    }

    // Each key of a vector's before and after.

    fn energy(state: &mut IntroEntryState) -> &mut Supply {
        match &mut state.samus {
            Presence::Awaited(energy) => energy,
            Presence::Created(samus) => &mut samus.health.energy,
        }
    }

    fn read_shared(state: &mut IntroEntryState, key: &str) -> Option<Value> {
        let missiles = state.supplies.ammunition[Ammunition::Missiles];
        Some(match key {
            "actor_started" => Value::Boolean(matches!(state.samus, Presence::Created(_))),
            "energy" => num(energy(state).current),
            "energy_capacity" => num(energy(state).maximum),
            "missiles" => num(missiles.current),
            "missile_capacity" => num(missiles.maximum),
            "other_supplies" => others(&state.supplies),
            "bindings" => map_value(&state.controls),
            "moonwalk" => Value::Boolean(state.settings.moonwalk),
            _ => return None,
        })
    }

    fn write_shared(state: &mut IntroEntryState, key: &str, v: &Value) -> bool {
        let missiles = &mut state.supplies.ammunition[Ammunition::Missiles];
        match key {
            "actor_started" => {}
            "energy" => energy(state).current = int(v),
            "energy_capacity" => energy(state).maximum = int(v),
            "missiles" => missiles.current = int(v),
            "missile_capacity" => missiles.maximum = int(v),
            "other_supplies" => set_others(&mut state.supplies, v),
            "bindings" => state.controls = map(v),
            "moonwalk" => state.settings.moonwalk = v.as_bool().unwrap(),
            _ => return false,
        }
        true
    }

    fn read_body(s: &IntroSamus, key: &str) -> Option<Value> {
        let m = &s.movement;
        let h = &s.history;
        Some(match key {
            "centre" => position_value(m.centre),
            "previous" => position_value(h.previous_centre),
            "poses" => Value::Array(
                [m.pose, h.prior_pose, h.older_pose]
                    .map(|p| word(pose_name(p)))
                    .to_vec(),
            ),
            "radius" => nums([h.radius.x.0, h.radius.y.0]),
            "clip" => nums([s.appearance.clip.step, s.appearance.clip.hold_frames]),
            "cannon_delay" => num(s.appearance.cannon_wait),
            "horizontal_speed" => {
                let [px, sub] = split(m.horizontal_speed.size);
                Value::Array(vec![
                    num(px),
                    num(sub),
                    word(side_name(m.horizontal_speed.side)),
                ])
            }
            "dash" => nums(split(m.dash)),
            "vertical_speed" => nums(split(m.vertical_speed.0)),
            "phase" => word(match m.footing {
                Footing::Ground => "ground",
                Footing::Air => "air",
            }),
            "bounces" => num(match m.bounces {
                Bounces::None => 0,
                Bounces::Once => 1,
                Bounces::Twice => 2,
            }),
            "dashing" => Value::Boolean(m.dash_mode == DashMode::Dashing),
            _ => return read_memory(s, key),
        })
    }

    fn read_memory(s: &IntroSamus, key: &str) -> Option<Value> {
        let memory = &s.movement.memory;
        Some(match key {
            "follows_pad" => Value::Boolean(memory.pad == PadFollowing::Follows),
            "seated" => Value::Boolean(memory.seating == Seating::Seated),
            "jump_held" => num(memory.jump_held_frames),
            "push" => Value::Array(vec![
                num(memory.push.left.frames().into()),
                word(side_name(memory.push.side)),
            ]),
            "getaway" => word(match memory.getaway {
                GetawayShove::None => "none",
                GetawayShove::Shoving => "shoving",
            }),
            "pose_choices" => Value::Array(
                std::iter::once(memory.pose_choices.latest)
                    .chain(memory.pose_choices.before)
                    .map(|p| word(pose_name(p)))
                    .collect(),
            ),
            "travels" => Value::Array(
                TRAVEL_ORDER
                    .iter()
                    .map(|d| Value::Integer(i64::from(memory.travels[*d].0.0)))
                    .collect(),
            ),
            "last_jump_button" => word(match memory.last_jump_button {
                JumpButton::Up => "up",
                JumpButton::Down => "down",
            }),
            _ => return read_health(s, key),
        })
    }

    fn read_health(s: &IntroSamus, key: &str) -> Option<Value> {
        let h = &s.health;
        let w = &s.weapons;
        Some(match key {
            "previous_energy" => num(h.previous_energy),
            "energy_fraction" => num(h.energy_fraction),
            "pending_loss" => nums([h.pending_loss.whole, h.pending_loss.fraction]),
            "warning" => Value::Boolean(h.warning == LowEnergyWarning::Sounding),
            "protection" => num(h.protection_frames),
            "knockback" => num(h.knockback_frames),
            "selection" => word(selection_name(w.selection)),
            "cooldown" => num(w.cooldown_frames),
            "shots" => num(w.shots_counted),
            "slot_fractions" => Value::Array(
                w.slots
                    .iter()
                    .map(|slot| nums([slot.retained.x, slot.retained.y]))
                    .collect(),
            ),
            "saved_bindings" => map_value(&s.players_controls),
            _ => return None,
        })
    }

    fn write_samus(s: &mut IntroSamus, key: &str, v: &Value) -> bool {
        match key {
            "centre" => s.movement.centre = position(v),
            "previous" => s.history.previous_centre = position(v),
            "poses" => {
                let names: Vec<&str> = list(v).iter().map(text).collect();
                s.movement.pose = pose(names[0]);
                s.history.prior_pose = pose(names[1]);
                s.history.older_pose = pose(names[2]);
            }
            "clip" => {
                let c = ints(v);
                s.appearance.clip.step = c[0];
                s.appearance.clip.hold_frames = c[1];
            }
            "cannon_delay" => s.appearance.cannon_wait = int(v),
            "cooldown" => s.weapons.cooldown_frames = int(v),
            "shots" => s.weapons.shots_counted = int(v),
            "selection" => s.weapons.selection = selection(text(v)),
            "saved_bindings" => s.players_controls = map(v),
            _ => return false,
        }
        true
    }

    fn read(state: &mut IntroEntryState, key: &str) -> Value {
        if let Some(value) = read_shared(state, key) {
            return value;
        }
        let Presence::Created(samus) = &state.samus else {
            panic!("{key} read before she exists");
        };
        read_body(samus, key).unwrap_or_else(|| panic!("unknown key {key}"))
    }

    fn write(state: &mut IntroEntryState, key: &str, v: &Value) {
        if write_shared(state, key, v) {
            return;
        }
        let Presence::Created(samus) = &mut state.samus else {
            panic!("{key} set before she exists");
        };
        assert!(
            write_samus(samus, key, v),
            "unknown or unsettable key {key}"
        );
    }

    fn restore(state: &mut IntroEntryState, before: &Table) {
        if before.get("actor_started").and_then(Value::as_bool) == Some(true) {
            let created_by = EquipmentChange {
                missiles: state.supplies.ammunition[Ammunition::Missiles],
                map: ControlMapChoice::Default,
            };
            receive(state, &Rules::reference(), IntroInput::Change(created_by));
        }
        for (key, value) in before {
            write(state, key, value);
        }
    }

    fn run(vector: &Table, start: IntroEntryState) -> IntroEntryState {
        let mut state = start;
        if let Some(Value::Table(before)) = vector.get("before") {
            restore(&mut state, before);
        }
        let rules = rules(vector);
        let input = vector.get("input");
        match text(&vector["event"]) {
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
            "hold" => assert!(input.is_none(), "a hold has no input"),
            other => panic!("unknown event {other}"),
        }
        state
    }

    fn mismatches(state: &mut IntroEntryState, after: &Table) -> Vec<String> {
        after
            .iter()
            .filter_map(|(key, expected)| {
                let actual = read(state, key);
                (actual != *expected).then(|| format!("{key}: expected {expected}, got {actual}"))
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
                .map_or_else(blank_state, |c| results[text(c)].clone());
            let mut state = run(&vector, start);
            let after = vector["after"].as_table().unwrap();
            failures.extend(
                mismatches(&mut state, after)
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
        for behaviour in CATALOGUE {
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
        for id in [
            BehaviourId::SamusEntersTheIntro,
            BehaviourId::IntroLendsHerEquipment,
        ] {
            assert_eq!(CATALOGUE.iter().filter(|b| b.id == id).count(), 1);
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
        receive(&mut state, &Rules::reference(), IntroInput::Change(lend));
        let text = toml::to_string(&state).unwrap();
        let back: IntroEntryState = toml::from_str(&text).unwrap();
        assert_eq!(back, state);
    }
}
