use crate::shaft_entry::state::{DoorPlacement, PlaceHaze};
use types::room_cell::{CellKind, RoomCell};
use types::{Cell, Pair};

const DOOR_ROWS: [u16; 4] = [0, 1, 2, 3];

pub const CLOSING_PLACEMENT_TOP: Cell = Pair { x: 15, y: 38 };

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShaftVersion {
    Ordinary,
    Escape,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FirstBlockScriptTurn {
    Later,
    SameTurn,
}

pub trait RoomGrid {
    fn cell(&self, at: Cell) -> RoomCell;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CellChange {
    pub at: Cell,
    pub cell: RoomCell,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RoomSetup {
    Unchanged,
    Sealed {
        cells: Box<[CellChange; 4]>,
        placement: DoorPlacement,
        haze: PlaceHaze,
    },
}

#[must_use]
pub fn start_room_setup(
    version: ShaftVersion,
    door_top: Cell,
    grid: &impl RoomGrid,
    first_block_turn: FirstBlockScriptTurn,
) -> RoomSetup {
    match version {
        ShaftVersion::Ordinary => RoomSetup::Unchanged,
        ShaftVersion::Escape => {
            let pending = DoorPlacement::Pending(door_top);
            RoomSetup::Sealed {
                cells: Box::new(closed_cells(door_top, grid)),
                placement: match first_block_turn {
                    FirstBlockScriptTurn::Later => pending,
                    FirstBlockScriptTurn::SameTurn => block_script_turn(pending),
                },
                haze: PlaceHaze,
            }
        }
    }
}

#[must_use]
pub const fn block_script_turn(placement: DoorPlacement) -> DoorPlacement {
    match placement {
        DoorPlacement::Absent | DoorPlacement::Pending(_) => DoorPlacement::Absent,
    }
}

fn closed_cells(door_top: Cell, grid: &impl RoomGrid) -> [CellChange; 4] {
    DOOR_ROWS.map(|down| {
        let at = Pair {
            x: door_top.x,
            y: door_top.y.wrapping_add(down),
        };
        CellChange {
            at,
            cell: RoomCell {
                kind: CellKind::Solid,
                ..grid.cell(at)
            },
        }
    })
}
