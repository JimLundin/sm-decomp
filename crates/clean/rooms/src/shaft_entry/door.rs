use crate::shaft_entry::state::DoorPlacement;
use tilemap::RoomCells;
use types::room_cell::CellKind;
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
        ShaftVersion::Escape => {
            close(door_top, cells)?;
            Some(RoomSetup::Sealed(DoorPlacement::Pending(door_top)))
        }
    }
}

#[must_use]
pub const fn block_script_turn(placement: DoorPlacement) -> DoorPlacement {
    match placement {
        DoorPlacement::Absent | DoorPlacement::Pending(_) => DoorPlacement::Absent,
    }
}

fn close(door_top: Cell, cells: &mut RoomCells) -> Option<()> {
    let door = DOOR_ROWS.map(|down| Pair {
        x: door_top.x,
        y: door_top.y.wrapping_add(down),
    });
    if door.iter().any(|&at| cells.get(at).is_none()) {
        return None;
    }
    for at in door {
        cells.get_mut(at)?.kind = CellKind::Solid;
    }
    Some(())
}
