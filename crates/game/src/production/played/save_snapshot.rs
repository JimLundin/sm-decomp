use ::save_files::{ContentFlags, Gear, PlayerProfile, Progress, RunSnapshot, Stored};
use data::map::MapCells;
use hud::HudState;
use session::progress::{DoorId, LocationId, Remembered};
use types::save_files::ExploredCells;
use types::supplies::Stock;
use types::{Area, StationId};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SaveLocation {
    pub area: Area,
    pub station: StationId,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Capture {
    pub run: RunSnapshot,
    pub live_map: ExploredCells,
    pub location: SaveLocation,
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
    room: &super::State,
    progress: &session::progress::Progress,
    location: SaveLocation,
) -> Option<Capture> {
    let session::progress::Progress {
        inventory,
        emptied: Remembered(emptied),
        opened: Remembered(opened),
        ..
    } = progress;
    let core::num::Wrapping(item_count) = progress.items_placed;
    let run = RunSnapshot {
        profile: captured_profile(&selected.profile, room, inventory),
        progress: Progress {
            events: progress.events,
            bosses: progress.defeated,
            item_count,
            items: ContentFlags(emptied.iter().map(|&LocationId(id)| id).collect()),
            doors: ContentFlags(opened.iter().map(|&DoorId(id)| id).collect()),
            maps_collected: types::Set::from_fn(|area| progress.maps[area].is_known()),
            changed_locations: selected.progress.changed_locations.clone(),
            stations: selected.progress.stations.clone(),
            elevators: selected.progress.elevators.clone(),
            pass_through: selected.progress.pass_through.clone(),
        },
        maps: selected.maps.clone(),
        restart: selected.restart,
        tail: selected.tail.clone(),
        history: selected.history.clone(),
    };

    let live_map = explored(&room.hud).to_bitmap().to_vec();
    Some(Capture {
        run,
        live_map: ExploredCells::new(live_map)?,
        location,
    })
}

fn captured_profile(
    selected: &PlayerProfile,
    room: &super::State,
    inventory: &session::progress::Inventory,
) -> PlayerProfile {
    let supplies = &inventory.supplies;
    PlayerProfile {
        owned: Gear {
            items: inventory.items,
            beams: inventory.beams,
            unnamed: selected.owned.unnamed,
        },
        in_use: equipped(inventory, selected.in_use.unnamed),
        energy: Stock {
            count: room.health.energy.whole.get(),
            capacity: supplies.energy_capacity.get(),
        },
        reserves: Stock {
            count: supplies.reserve.energy.get(),
            capacity: supplies.reserve.capacity.get(),
        },
        reserve_mode: Stored::Known(supplies.reserve.mode),
        ammunition: supplies.ammunition,
        weapon: room.hud.selection.item().map(Stored::Known),
        play_time: room.play_time,
        ..selected.clone()
    }
}

pub(super) fn explored(hud: &HudState) -> MapCells {
    crate::exact::save_files::explored_cells(&hud.explored)
}
