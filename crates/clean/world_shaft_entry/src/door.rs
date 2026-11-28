//! The way in closes behind her during the escape: four cells turn solid, with a placement that retires.

use types::shaft_entry::{CellKind, DoorPlacement, PlaceHaze, RoomCell};
use types::{Cell, Pair};

/// Spec: `ShaftDoorSeals`. How far below the anchor each of the four door cells lies, in cells.
const DOOR_ROWS: [u16; 4] = [0, 1, 2, 3];

/// Spec: `ShaftDoorSeals`. The escape version's closing placement as its room content gives
/// it: column 15, row 38, counted from 0 at the top left of the 16 by 48 cell room.
pub const CLOSING_PLACEMENT_TOP: Cell = Pair { x: 15, y: 38 };

/// Spec: `ShaftDoorSeals`. Which version of the shaft progress selected for the room load.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShaftVersion {
    /// The shaft before the escape.
    Ordinary,
    /// The shaft during the escape.
    Escape,
}

/// Spec: `ShaftDoorSeals`. Whether the first block-script turn falls on the setup's own turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FirstBlockScriptTurn {
    /// It comes on a later turn: the placement stays pending.
    Later,
    /// It comes on this turn, after the setup: the placement retires at once.
    SameTurn,
}

/// The room grid as the caller holds it, already built for the destination room.
pub trait RoomGrid {
    /// The cell at a column and row of the room.
    fn cell(&self, at: Cell) -> RoomCell;
}

/// A cell of the room grid to overwrite.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CellChange {
    /// Which cell.
    pub at: Cell,
    /// What it now holds.
    pub cell: RoomCell,
}

/// What a version's room setup changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomSetup {
    /// The cells and the placement are unchanged.
    Unchanged,
    /// The door is closed.
    Sealed {
        /// The four door cells, now solid.
        cells: [CellChange; 4],
        /// The temporary placement after this turn.
        placement: DoorPlacement,
        /// A haze for Ceres haze to place.
        haze: PlaceHaze,
    },
}

/// Spec: `ShaftDoorSeals`. A version's room setup, run each time room loading loads the shaft,
/// with the door's top cell from room content.
///
/// The ordinary version changes nothing. The escape version makes the four cells from
/// `door_top` down solid, whatever kind each had, keeping their looks, flips and marks; places
/// a haze; and keeps a temporary placement for the four cells. Every other cell of the grid,
/// of whatever kind, is left as it was. When the first block-script turn falls on this turn,
/// the setup comes first and the placement retires on the same turn, the cells still solid.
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
                cells: closed_cells(door_top, grid),
                placement: match first_block_turn {
                    FirstBlockScriptTurn::Later => pending,
                    FirstBlockScriptTurn::SameTurn => block_script_turn(pending),
                },
                haze: PlaceHaze,
            }
        }
    }
}

/// Spec: `ShaftDoorSeals`. The temporary placement's first block-script turn retires it; the
/// four cells stay solid, so the grid is unchanged.
#[must_use]
pub const fn block_script_turn(placement: DoorPlacement) -> DoorPlacement {
    match placement {
        DoorPlacement::Absent | DoorPlacement::Pending(_) => DoorPlacement::Absent,
    }
}

/// The four door cells from the anchor down, each made solid with its look, flips and mark kept.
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
