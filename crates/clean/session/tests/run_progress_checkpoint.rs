use core::num;

use session::progress::{
    Ammo, DoorId, LocationId, MapStatus, Progress, Report, ReserveMode, Rules, WholeEnergy,
    ZebetiteCount,
};
use types::{Area, Beam, BossKind, Event, Item, StationId};

const SAVED_RESERVE_ENERGY: WholeEnergy = WholeEnergy::new(60).unwrap();
const SAVED_RESERVE_CAPACITY: WholeEnergy = WholeEnergy::new(100).unwrap();

fn populated_progress() -> Progress {
    let mut progress = Progress::default();
    let inventory = &mut progress.inventory;
    inventory.items[Item::Bombs] = true;
    inventory.items[Item::MorphBall] = true;
    inventory.items_switched_on[Item::Bombs] = true;
    inventory.beams[Beam::Ice] = true;
    inventory.beams_switched_on[Beam::Plasma] = true;
    inventory.supplies.energy_capacity = WholeEnergy::MAX;
    inventory.supplies.reserve.energy = SAVED_RESERVE_ENERGY;
    inventory.supplies.reserve.capacity = SAVED_RESERVE_CAPACITY;
    inventory.supplies.reserve.mode = ReserveMode::Manual;
    inventory.supplies.ammunition[Ammo::Missiles].count = 7;
    inventory.supplies.ammunition[Ammo::Missiles].capacity = 3;
    inventory.supplies.ammunition[Ammo::SuperMissiles].capacity = u16::MAX;
    inventory.supplies.ammunition[Ammo::PowerBombs].count = u16::MAX;
    progress.events[Event::TourianOpen] = true;
    progress.zebetites = ZebetiteCount::ALL;
    progress.defeated[Area::Ceres][BossKind::MainBoss] = true;
    progress.emptied.0.extend([LocationId(15), LocationId(3)]);
    progress.opened.0.extend([DoorId(9), DoorId(4)]);
    progress.maps[Area::Tourian] = MapStatus::OnArrival;
    progress.maps[Area::Norfair] = MapStatus::Downloaded;
    progress.stations[Area::Crateria].extend([StationId(3), StationId(0)]);
    progress.items_placed = num::Wrapping(u16::MAX);
    progress
}

#[test]
fn the_whole_progress_checkpoints_in_deterministic_order() {
    let progress = populated_progress();
    let checkpoint = toml::to_string(&progress).unwrap();
    let restored = toml::from_str::<Progress>(&checkpoint).unwrap();
    assert_eq!(restored, progress);

    let mut reordered = restored;
    reordered.emptied.0 = [LocationId(3), LocationId(15)].into();
    reordered.opened.0 = [DoorId(4), DoorId(9)].into();
    reordered.stations[Area::Crateria] = [StationId(0), StationId(3)].into();
    assert_eq!(toml::to_string(&reordered).unwrap(), checkpoint);
}

fn with_integer(checkpoint: &str, tables: &[&str], key: &str, value: i64) -> (String, bool) {
    let header = format!("[{}]", tables.join("."));
    let prefix = format!("{key} = ");
    let mut in_table = tables.is_empty();
    let mut found = false;
    let mut lines = Vec::new();
    for line in checkpoint.lines() {
        if line.starts_with('[') {
            in_table = line == header;
        }
        if in_table && !found && line.starts_with(&prefix) {
            found = true;
            lines.push(format!("{prefix}{value}"));
        } else {
            lines.push(line.to_owned());
        }
    }
    (lines.join("\n"), found)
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
        let (invalid, found) = with_integer(&checkpoint, tables, key, bound);
        assert!(
            found,
            "no {tables:?} {key} in the checkpoint:\n{checkpoint}"
        );
        assert!(
            toml::from_str::<Progress>(&invalid).is_err(),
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
    progress.apply(&Rules::reference(), &[Report::ZebetiteDestroyed]);
    assert_eq!(progress.zebetites, ZebetiteCount::ALL);
}
