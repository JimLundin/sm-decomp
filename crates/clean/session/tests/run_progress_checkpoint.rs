use core::num;
use std::collections::BTreeSet;

use enum_map::enum_map;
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
                ammunition: enum_map! {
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
                },
            },
        },
        events: set_of([Event::TourianOpen]),
        zebetites: ZebetiteCount::ALL,
        defeated: enum_map! {
            Area::Ceres => set_of([BossKind::MainBoss]),
            _ => Set::default(),
        },
        emptied: Remembered([LocationId(15), LocationId(3)].into()),
        opened: Remembered([DoorId(9), DoorId(4)].into()),
        maps: enum_map! {
            Area::Tourian => MapStatus::OnArrival,
            Area::Norfair => MapStatus::Downloaded,
            _ => MapStatus::default(),
        },
        stations: enum_map! {
            Area::Crateria => [StationId(3), StationId(0)].into(),
            _ => BTreeSet::new(),
        },
        items_placed: num::Wrapping(u16::MAX),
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

fn with_integer(checkpoint: &str, tables: &[&str], key: &str, value: i64) -> Option<String> {
    let header = format!("[{}]", tables.join("."));
    let prefix = format!("{key} = ");
    let mut current_table = None;
    let target = checkpoint.lines().position(|line| {
        if line.starts_with('[') {
            current_table = Some(line);
        }
        if !line.starts_with(&prefix) {
            return false;
        }
        current_table == Some(header.as_str()) || current_table.is_none() && tables.is_empty()
    })?;
    Some(
        checkpoint
            .lines()
            .enumerate()
            .map(|(index, line)| {
                if index == target {
                    format!("{prefix}{value}")
                } else {
                    line.to_owned()
                }
            })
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
            &["inventory", "supplies"][..],
            "energy_capacity",
            above_energy,
        ),
        (
            &["inventory", "supplies", "reserve"][..],
            "capacity",
            above_energy,
        ),
        (
            &["inventory", "supplies", "reserve"][..],
            "energy",
            above_energy,
        ),
        (&[][..], "zebetites", above_zebetites),
    ] {
        let Some(invalid) = with_integer(&checkpoint, tables, key, bound) else {
            panic!("no {tables:?} {key} in the checkpoint:\n{checkpoint}");
        };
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
