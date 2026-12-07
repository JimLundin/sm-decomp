use ::save_files::{Gear, RunSnapshot, Stored};
use data::map::MapCells;
use hud::{self as hud, HudState, SelectableItem, Selection};
use types::save_files::ExploredCells;
use types::supplies::{Ammo, Selectable, Stock};
use types::{Area, Pair, StationId};

pub(super) const fn selected_item(selection: Selection) -> Option<Selectable> {
    match selection.item() {
        None => None,
        Some(SelectableItem::Ammo(hud::Ammo::Missiles)) => Some(Selectable::Ammo(Ammo::Missiles)),
        Some(SelectableItem::Ammo(hud::Ammo::SuperMissiles)) => {
            Some(Selectable::Ammo(Ammo::SuperMissiles))
        }
        Some(SelectableItem::Ammo(hud::Ammo::PowerBombs)) => {
            Some(Selectable::Ammo(Ammo::PowerBombs))
        }
        Some(SelectableItem::GrappleBeam) => Some(Selectable::GrappleBeam),
        Some(SelectableItem::XRayScope) => Some(Selectable::XRayScope),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Capture {
    pub run: RunSnapshot,
    pub live_map: ExploredCells,
    pub location: (Area, StationId),
}

#[must_use]
pub fn capture(
    selected: &RunSnapshot,
    room: &super::State,
    location: (Area, StationId),
) -> Option<Capture> {
    let mut run = selected.clone();
    let progress = &room.progress;
    let inventory = &progress.inventory;
    let supplies = &inventory.supplies;
    run.profile.owned = Gear {
        items: inventory.items,
        beams: inventory.beams,
        unnamed: selected.profile.owned.unnamed,
    };
    run.profile.in_use = Gear {
        items: inventory.items_switched_on,
        beams: inventory.beams_switched_on,
        unnamed: selected.profile.in_use.unnamed,
    };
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
    run.profile.weapon = Stored::Known(selected_item(room.hud.selection));
    run.profile.play_time = room.play_time;
    run.progress.events = progress.events;
    run.progress.bosses = progress.defeated;
    run.progress.item_count = progress.items_placed.0;
    run.progress.items.0 = progress.emptied.0.iter().map(|place| place.0).collect();
    run.progress.doors.0 = progress.opened.0.iter().map(|door| door.0).collect();
    run.progress.maps_collected = enum_map::EnumMap::from_fn(|area| progress.maps[area].is_known());

    let live_map = explored(&room.hud).to_bitmap().to_vec();
    Some(Capture {
        run,
        live_map: ExploredCells::new(live_map)?,
        location,
    })
}

pub(super) fn explored(hud: &HudState) -> MapCells {
    MapCells(core::array::from_fn(|y| {
        let y = i32::try_from(y).unwrap_or_default();
        (0..64).rev().fold(0, |row, x| {
            (row << 1) | u64::from(hud.explored.contains(Pair { x, y }))
        })
    }))
}
