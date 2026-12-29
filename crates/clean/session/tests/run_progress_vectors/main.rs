#![cfg(test)]

mod support;

use core::num;
use std::fmt::Debug;

use enum_map::enum_map;

use session::progress::{
    Ammo, Asked, Condition, EnteredRoom, Inventory, Progress, Reserve, Rules, Stock, Supplies,
    Version, WholeEnergy,
};
use support::{
    Answers, Asks, Check, DoorMemory, ItemLocation, MapKnowledge, State, Vector, VectorFile,
};
use types::{Area, DoorwayId};

fn read(text: &str) -> Result<VectorFile, toml::de::Error> {
    toml::from_str(text)
}

fn vectors() -> Vec<Vector> {
    let file: VectorFile = vector_file::load("run-progress").expect("the vector file reads");
    file.vector
}

fn answer(asks: &Asks, progress: &Progress, area: Area, rules: &Rules) -> Answers {
    let room = EnteredRoom {
        area,
        entered_by: asks.entered_by.map(DoorwayId),
    };
    let room_state =
        |conditional: Vec<Condition>| match room.choose(progress, conditional.iter().copied()) {
            Version::Conditional(index) => index,
            Version::Default => conditional.len(),
        };
    let item_at = |location| {
        if progress.emptied.has(location) {
            ItemLocation::Emptied
        } else {
            ItemLocation::Stocked
        }
    };
    let remembered_door = |door| {
        if progress.opened.has(door) {
            DoorMemory::Opened
        } else {
            DoorMemory::Unopened
        }
    };
    let map_knowledge = |&region| {
        if progress.maps[region].is_known() {
            MapKnowledge::Known
        } else {
            MapKnowledge::Unknown
        }
    };
    Answers {
        room_state: asks.room_states().map(room_state),
        percentage: if asks.percentage == support::AskFor::Read {
            Some(progress.inventory.item_percentage(rules))
        } else {
            None
        },
        emptied: asks.emptied().map(|q| q.into_iter().map(item_at).collect()),
        opened: asks
            .opened()
            .map(|q| q.into_iter().map(remembered_door).collect()),
        map_known: asks
            .map_known
            .as_ref()
            .map(|q| q.iter().map(map_knowledge).collect()),
        zebetites: if asks.zebetites == support::AskFor::Read {
            Some(progress.zebetites.get())
        } else {
            None
        },
    }
}

fn difference<T: PartialEq + Debug>(field: &str, actual: &T, expected: &T) -> Option<String> {
    if actual == expected {
        None
    } else {
        Some(format!("{field}: expected {expected:?}, actual {actual:?}"))
    }
}

fn ammo_difference(ammo: Ammo, stock: Stock, expected: &Supplies) -> Option<String> {
    difference(
        &format!("ammunition.{ammo:?}"),
        &stock,
        &expected.ammunition[ammo],
    )
}

fn differences(actual: &Progress, expected: &Progress) -> Vec<String> {
    let a = &actual.inventory;
    let e = &expected.inventory;
    let ammunition = a
        .supplies
        .ammunition
        .iter()
        .map(|(ammo, &stock)| ammo_difference(ammo, stock, &e.supplies));
    let observed = actual;
    let wanted = expected;
    let fields: Vec<String> = [
        difference("items", &a.items, &e.items),
        difference("equipped", &a.items_switched_on, &e.items_switched_on),
        difference("beams", &a.beams, &e.beams),
        difference("beams_equipped", &a.beams_switched_on, &e.beams_switched_on),
        difference(
            "energy_capacity",
            &a.supplies.energy_capacity,
            &e.supplies.energy_capacity,
        ),
        difference("reserve", &a.supplies.reserve, &e.supplies.reserve),
    ]
    .into_iter()
    .chain(ammunition)
    .chain([
        difference("events", &observed.events, &wanted.events),
        difference("zebetites", &observed.zebetites, &wanted.zebetites),
        difference("defeated", &observed.defeated, &wanted.defeated),
        difference("emptied", &observed.emptied, &wanted.emptied),
        difference("opened", &observed.opened, &wanted.opened),
        difference("maps", &observed.maps, &wanted.maps),
        difference("stations", &observed.stations, &wanted.stations),
        difference("items_placed", &observed.items_placed, &wanted.items_placed),
    ])
    .flatten()
    .collect();
    if fields.is_empty() {
        difference("progress", actual, expected)
            .into_iter()
            .collect()
    } else {
        fields
    }
}

fn case_result(vector: &Vector) -> Result<(), String> {
    let at = format!("{} ({})", vector.id, vector.source);
    vector_file::case_result(&at, &run(vector))
}

fn run(vector: &Vector) -> Vec<String> {
    let before = vector.before.progress();
    let rules = vector.rules();
    match vector.check() {
        Check::Frame {
            reports,
            after,
            asked,
        } => {
            let mut progress = before;
            let actual = progress.apply(&rules, &reports);
            differences(&progress, &after)
                .into_iter()
                .chain(difference("fill_energy", &actual, &asked))
                .collect()
        }
        Check::Asks { asks, answers } => {
            let answers_given = answer(&asks, &before, vector.area, &rules);
            difference("answers", &answers_given, answers.as_ref())
                .into_iter()
                .collect()
        }
    }
}

#[test]
fn every_vector_passes() {
    let _ = vector_file::check_cases(vectors().iter().map(case_result))
        .expect("every vector case passes");
}

#[test]
fn a_new_file_is_the_headers_start() {
    let header = State::default().progress();
    let failures = differences(&Progress::default(), &header);
    assert_eq!(failures.len(), 0, "{}", failures.join("\n"));
}

#[test]
fn percentages_do_not_wrap_at_a_word() {
    let rules = Rules {
        divisors: enum_map! { _ => num::NonZeroU16::MIN },
        ..Rules::reference()
    };
    let starting_inventory = Progress::default().inventory;
    let supplies = starting_inventory.supplies;
    let reserve = supplies.reserve;
    let inventory = Inventory {
        supplies: Supplies {
            energy_capacity: WholeEnergy::MAX,
            reserve: Reserve {
                capacity: WholeEnergy::MAX,
                ..reserve
            },
            ammunition: supplies.ammunition.map(|_, stock| Stock {
                capacity: u16::MAX,
                ..stock
            }),
        },
        ..starting_inventory
    };
    assert_eq!(inventory.item_percentage(&rules), 262_139);
}

#[test]
fn an_empty_batch_requests_nothing() {
    let mut progress = Progress::default();
    assert_eq!(progress.apply(&Rules::reference(), &[]), Asked::Nothing);
}

fn frame(before: &str, reports: &str) -> String {
    format!(
        "[[vector]]\nid = \"x\"\nsource = \"constructed\"\nentries = []\narea = \"Crateria\"\n\
         before = {before}\nreports = [{reports}]\nafter = {{}}\n"
    )
}

fn ruled(rules: &str) -> String {
    format!(
        "[[vector]]\nid = \"x\"\nsource = \"constructed\"\nentries = []\nrules = {rules}\n\
         area = \"Crateria\"\nbefore = {{}}\nreports = []\nafter = {{}}\n"
    )
}

const DIVISORS: &str =
    "divisors = { energy = 100, reserve = 100, missiles = 5, super_missiles = 5, power_bombs = 5 }";

fn questions(asks: &str, answers: &str) -> String {
    format!(
        "[[vector]]\nid = \"x\"\nsource = \"constructed\"\nentries = []\narea = \"Crateria\"\n\
         before = {{}}\nasks = {asks}\nanswers = {answers}\n"
    )
}

#[test]
fn unknown_keys_and_names_fail_in_every_table() {
    let known = [
        frame("{}", "{ report = \"ZebetiteDestroyed\" }"),
        frame("{ reserve_mode = \"NoTank\" }", ""),
        frame(
            "{ capacity = { energy = 1 }, maps = { Tourian = \"OnArrival\" } }",
            "",
        ),
        frame(
            "{}",
            "{ report = \"Taken\", item = \"MissileTank\", amount = 5 }",
        ),
        frame(
            "{}",
            "{ report = \"LeftArea\", area = \"Tourian\" }, { report = \"Defeated\", \
             boss = \"Torizo\", area = \"Norfair\" }, { report = \"Saved\", station = 0, \
             area = \"Ceres\" }, { report = \"MapStation\", area = \"Maridia\" }, \
             { report = \"MapOnArrival\", area = \"WreckedShip\" }",
        ),
        questions(
            "{ room_states = [{ when = \"Always\" }] }",
            "{ room_state = 0 }",
        ),
        questions("{ emptied = [1], opened = [0, 2] }", "{}"),
        ruled("{}"),
        ruled(&format!(
            "{{ switches_off = {{ Ice = [\"Charge\", \"Wave\"] }}, {DIVISORS} }}"
        )),
    ];
    for text in &known {
        assert_eq!(
            read(text).err(),
            None,
            "a known vector fails to read:\n{text}"
        );
    }
    let unknown = [
        format!("{}extra = 1\n", known[0]),
        frame("{ extra = 1 }", ""),
        frame("{ capacity = { extra = 1 } }", ""),
        frame("{ maps = { Zebes = \"Downloaded\" } }", ""),
        frame("{ maps = { Tourian = \"Unmapped\" } }", ""),
        frame("{ defeated = { Ceres = [\"Ridley\"] } }", ""),
        frame("{ items = [\"Boots\"] }", ""),
        frame("{ reserve_mode = \"None\" }", ""),
        frame("{}", "{ report = \"ZebetiteDestroyed\", extra = 1 }"),
        frame("{}", "{ report = \"Exploded\" }"),
        frame("{}", "{ report = \"Taken\", item = \"Boots\" }"),
        frame("{}", "{ report = \"Taken\", item = \"Bombs\", extra = 1 }"),
        frame("{}", "{ report = \"Happened\", event = \"PlanetAsleep\" }"),
        frame("{}", "{ report = \"LeftArea\", area = \"Zebes\" }"),
        frame(
            "{}",
            "{ report = \"ZebetiteDestroyed\", area = \"Tourian\" }",
        ),
        frame(
            "{}",
            "{ report = \"ItemsPlaced\", count = 1, area = \"Norfair\" }",
        ),
        questions("{ extra = true }", "{}"),
        questions("{}", "{ extra = 0 }"),
        questions("{ room_states = [{ when = \"Always\", extra = 1 }] }", "{}"),
        questions("{ room_states = [{ when = \"Sometimes\" }] }", "{}"),
        questions("{ emptied = [{ location = 1 }] }", "{}"),
        questions("{ opened = [{ door = 1 }] }", "{}"),
        questions("{ map_known = [\"Zebes\"] }", "{}"),
        ruled("{ extra = 1 }"),
        ruled("{ switches_off = { Hyper = [\"Charge\"] } }"),
        ruled("{ switches_off = { Ice = [\"Hyper\"] } }"),
        ruled(&format!(
            "{{ {} }}",
            DIVISORS.replace(" }", ", extra = 1 }")
        )),
        ruled(&format!("{{ {} }}", DIVISORS.replace("energy", "health"))),
        ruled(&format!("{{ {} }}", DIVISORS.replace("100,", "0,"))),
    ];
    for text in &unknown {
        assert_ne!(
            read(text).err(),
            None,
            "an unknown key or name reads:\n{text}"
        );
    }
}

#[test]
fn duplicate_members_fail_to_read() {
    let duplicate = [
        frame("{ items = [\"Bombs\", \"Bombs\"] }", ""),
        frame("{ equipped = [\"Bombs\", \"Bombs\"] }", ""),
        frame("{ beams = [\"Ice\", \"Ice\"] }", ""),
        frame("{ beams_equipped = [\"Ice\", \"Ice\"] }", ""),
        frame("{ events = [\"PlanetAwake\", \"PlanetAwake\"] }", ""),
        frame(
            "{ defeated = { Ceres = [\"MainBoss\", \"MainBoss\"] } }",
            "",
        ),
        frame("{ emptied = [1, 1] }", ""),
        frame("{ opened = [2, 2] }", ""),
        frame("{ stations = { Crateria = [0, 0] } }", ""),
        questions(
            "{ room_states = [{ when = \"Defeated\", bosses = [\"Torizo\", \"Torizo\"] }, \
             { when = \"Always\" }] }",
            "{ room_state = 1 }",
        ),
    ];
    for text in &duplicate {
        let error = match read(text) {
            Err(error) => error,
            Ok(_) => panic!("duplicate members read:\n{text}"),
        };
        assert_ne!(error.to_string().find("duplicate member"), None, "{error}");
    }
}
