use crate::shaft_entry::state::DoorPlacement;
use tilemap::RoomCells;
use types::room_cell::{CellKind, RoomCell};
use types::{Cell, Pair};

const DOOR_ROWS: [u16; 4] = [0, 1, 2, 3];

pub const CLOSING_PLACEMENT_TOP: Cell = Pair { x: 15, y: 38 };

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum ShaftVersion {
    Ordinary,
    Escape,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomSetup {
    Unchanged,
    Sealed(DoorPlacement),
}

#[must_use]
pub fn start_room_setup(
    version: ShaftVersion,
    door_top: Cell,
    cells: &mut RoomCells,
) -> Option<RoomSetup> {
    match version {
        ShaftVersion::Ordinary => Some(RoomSetup::Unchanged),
        ShaftVersion::Escape => close(door_top, cells),
    }
}

#[must_use]
pub const fn block_script_turn(placement: DoorPlacement) -> DoorPlacement {
    match placement {
        DoorPlacement::Absent | DoorPlacement::Pending(_) => DoorPlacement::Absent,
    }
}

const fn door_cell(door_top: Cell, down: u16) -> Cell {
    let types::bounded::Sum { value, carry: _ } = types::bounded::add_words(door_top.y, down);
    Pair {
        x: door_top.x,
        y: value.get(),
    }
}

fn close(door_top: Cell, cells: &mut RoomCells) -> Option<RoomSetup> {
    let door = DOOR_ROWS.map(|down| door_cell(door_top, down));
    if door.iter().all(|&at| cells.get(at).is_some()) {
        for at in door {
            let cell = cells.get_mut(at)?;
            let solid = RoomCell {
                kind: CellKind::Solid,
                ..cell.clone()
            };
            cell.clone_from(&solid);
        }
        Some(RoomSetup::Sealed(DoorPlacement::Pending(door_top)))
    } else {
        None
    }
}
