use ::save_files::{Gear, RunSnapshot, Stored};
use data::map::MapCells;
use hud::HudState;
use types::save_files::ExploredCells;
use types::supplies::Stock;
use types::{Area, Pair, StationId};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Capture {
    pub run: RunSnapshot,
    pub live_map: ExploredCells,
    pub location: (Area, StationId),
}

pub(in crate::production) const fn equipped(
    inventory: &session::progress::Inventory,
    unnamed: ::save_files::UnnamedParts,
) -> Gear {
    Gear {
        items: inventory.items_switched_on,
        beams: inventory.beams_switched_on,
        unnamed,
    }
}

#[must_use]
pub fn capture(
    selected: &RunSnapshot,
    (room, progress): (&super::State, &session::progress::Progress),
    location: (Area, StationId),
) -> Option<Capture> {
    let mut run = selected.clone();
    let inventory = &progress.inventory;
    let supplies = &inventory.supplies;
    run.profile.owned = Gear {
        items: inventory.items,
        beams: inventory.beams,
        unnamed: selected.profile.owned.unnamed,
    };
    run.profile.in_use = equipped(inventory, selected.profile.in_use.unnamed);
    run.profile.energy = Stock {
        count: room.health.energy.whole.get(),
        capacity: supplies.energy_capacity.get(),
    };
    run.profile.reserves = Stock {
        count: supplies.reserve.energy.get(),
        capacity: supplies.reserve.capacity.get(),
    };
    run.profile.reserve_mode = Stored::Known(supplies.reserve.mode);
    run.profile.ammunition = supplies.ammunition;
    run.profile.weapon = Stored::Known(room.hud.selection.item());
    run.profile.play_time = room.play_time;
    run.progress.events = progress.events;
    run.progress.bosses = progress.defeated;
    run.progress.item_count = progress.items_placed.0;
    run.progress.items.0 = progress.emptied.0.iter().map(|place| place.0).collect();
    run.progress.doors.0 = progress.opened.0.iter().map(|door| door.0).collect();
    run.progress.maps_collected = types::Set::from_fn(|area| progress.maps[area].is_known());

    let live_map = explored(&room.hud).to_bitmap().to_vec();
    Some(Capture {
        run,
        live_map: ExploredCells::new(live_map)?,
        location,
    })
}

pub(super) fn explored(hud: &HudState) -> MapCells {
    MapCells(core::array::from_fn(|y| {
        let height = i32::try_from(y).unwrap_or_default();
        (0..64).rev().fold(0, |row, x| {
            (row << 1) | u64::from(hud.explored.contains(Pair { x, y: height }))
        })
    }))
}
