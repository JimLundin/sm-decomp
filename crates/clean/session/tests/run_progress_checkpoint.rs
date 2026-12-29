use core::num;
use std::collections::BTreeSet;

use enum_map::EnumMap;
use session::progress::{
    Ammo, DoorId, Inventory, LocationId, MapStatus, Progress, Remembered, Report, Reserve,
    ReserveMode, Rules, Stock, Supplies, WholeEnergy, ZebetiteCount,
};
use types::{Area, Beam, BossKind, Event, Item, Set, StationId, set_of};

const SAVED_RESERVE_ENERGY: WholeEnergy = WholeEnergy::new(60).unwrap();
const SAVED_RESERVE_CAPACITY: WholeEnergy = WholeEnergy::new(100).unwrap();

fn populated_progress() -> Progress {
    Progress {
        inventory: Inventory {
            items: set_of([Item::Bombs, Item::MorphBall]),
            items_switched_on: set_of([Item::Bombs]),
            beams: set_of([Beam::Ice]),
            beams_switched_on: set_of([Beam::Plasma]),
            supplies: Supplies {
                energy_capacity: WholeEnergy::MAX,
                reserve: Reserve {
                    energy: SAVED_RESERVE_ENERGY,
                    capacity: SAVED_RESERVE_CAPACITY,
                    mode: ReserveMode::Manual,
                },
                ammunition: EnumMap::from_fn(saved_stock),
            },
        },
        events: set_of([Event::TourianOpen]),
        zebetites: ZebetiteCount::ALL,
        defeated: EnumMap::from_fn(defeated_in),
        emptied: Remembered([LocationId(15), LocationId(3)].into()),
        opened: Remembered([DoorId(9), DoorId(4)].into()),
        maps: EnumMap::from_fn(map_in),
        stations: EnumMap::from_fn(stations_in),
        items_placed: num::Wrapping(u16::MAX),
    }
}

const fn saved_stock(ammo: Ammo) -> Stock {
    match ammo {
        Ammo::Missiles => Stock {
            count: 7,
            capacity: 3,
        },
        Ammo::SuperMissiles => Stock {
            count: 0,
            capacity: u16::MAX,
        },
        Ammo::PowerBombs => Stock {
            count: u16::MAX,
            capacity: 0,
        },
    }
}

fn defeated_in(area: Area) -> Set<BossKind> {
    match area {
        Area::Ceres => set_of([BossKind::MainBoss]),
        Area::Brinstar
        | Area::Crateria
        | Area::Maridia
        | Area::Norfair
        | Area::Tourian
        | Area::WreckedShip => Set::default(),
    }
}

fn map_in(area: Area) -> MapStatus {
    match area {
        Area::Tourian => MapStatus::OnArrival,
        Area::Norfair => MapStatus::Downloaded,
        Area::Brinstar | Area::Ceres | Area::Crateria | Area::Maridia | Area::WreckedShip => {
            MapStatus::default()
        }
    }
}

fn stations_in(area: Area) -> BTreeSet<StationId> {
    match area {
        Area::Crateria => [StationId(3), StationId(0)].into(),
        Area::Brinstar
        | Area::Ceres
        | Area::Maridia
        | Area::Norfair
        | Area::Tourian
        | Area::WreckedShip => BTreeSet::new(),
    }
}

#[test]
fn the_whole_progress_checkpoints_in_deterministic_order() {
    let progress = populated_progress();
    let checkpoint = toml::to_string(&progress).unwrap();
    let restored = toml::from_str::<Progress>(&checkpoint).unwrap();
    assert_eq!(restored, progress);

    let Progress {
        emptied: prior_emptied,
        opened: prior_opened,
        ..
    } = restored;
    let emptied = Remembered([LocationId(3), LocationId(15)].into());
    drop(prior_emptied);
    let opened = Remembered([DoorId(4), DoorId(9)].into());
    drop(prior_opened);
    let reordered = Progress {
        emptied,
        opened,
        stations: restored.stations.map(|area, stations| match area {
            Area::Crateria => [StationId(0), StationId(3)].into(),
            Area::Ceres
            | Area::Brinstar
            | Area::Norfair
            | Area::WreckedShip
            | Area::Maridia
            | Area::Tourian => stations,
        }),
        ..restored
    };
    assert_eq!(toml::to_string(&reordered).unwrap(), checkpoint);
}

fn table_at(checkpoint: &str, index: usize) -> Option<&str> {
    checkpoint
        .lines()
        .take(index.strict_add(1))
        .filter(|line| line.starts_with('['))
        .last()
}

fn is_target_table(table: Option<&str>, header: &str, tables: &[&str]) -> bool {
    table == Some(header) || table.is_none() && tables.is_empty()
}

fn with_integer(checkpoint: &str, tables: &[&str], key: &str, value: i64) -> Option<String> {
    let header = format!("[{}]", tables.join("."));
    let prefix = format!("{key} = ");
    let target = checkpoint.lines().enumerate().position(|(index, line)| {
        line.starts_with(&prefix) && is_target_table(table_at(checkpoint, index), &header, tables)
    })?;
    let replacement = format!("{prefix}{value}");
    Some(
        checkpoint
            .lines()
            .enumerate()
            .map(|(index, line)| checkpoint_line(line, index, target, &replacement))
            .collect::<Vec<String>>()
            .join("\n"),
    )
}

#[test]
fn checkpoint_loading_checks_energy_and_zebetite_bounds() {
    let checkpoint = toml::to_string(&populated_progress()).unwrap();
    let above_energy = i64::from(WholeEnergy::MAX.get()) + 1;
    let above_zebetites = i64::from(ZebetiteCount::ALL.get()) + 1;
    for (tables, key, bound) in [
        (
            ["inventory", "supplies"].as_slice(),
            "energy_capacity",
            above_energy,
        ),
        (
            ["inventory", "supplies", "reserve"].as_slice(),
            "capacity",
            above_energy,
        ),
        (
            ["inventory", "supplies", "reserve"].as_slice(),
            "energy",
            above_energy,
        ),
        ([].as_slice(), "zebetites", above_zebetites),
    ] {
        let written = with_integer(&checkpoint, tables, key, bound);
        assert_ne!(
            written, None,
            "no {tables:?} {key} in the checkpoint:\n{checkpoint}"
        );
        let invalid = written.expect("the checkpoint has the integer");
        assert_ne!(
            toml::from_str::<Progress>(&invalid).err(),
            None,
            "accepted {tables:?} {key}"
        );
    }
}

#[test]
fn zebetites_stop_at_four() {
    assert_eq!(ZebetiteCount::new(0), Some(ZebetiteCount::NONE));
    assert_eq!(ZebetiteCount::new(4), Some(ZebetiteCount::ALL));
    assert_eq!(ZebetiteCount::new(5), None);
    let mut progress = populated_progress();
    let _ = progress.apply(&Rules::reference(), &[Report::ZebetiteDestroyed]);
    assert_eq!(progress.zebetites, ZebetiteCount::ALL);
}

fn checkpoint_line(line: &str, index: usize, target: usize, replacement: &str) -> String {
    if index == target {
        replacement.to_owned()
    } else {
        line.to_owned()
    }
}
