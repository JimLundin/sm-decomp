//! The intro's playable rooms (world-intro-rooms).
//!
//! The collision grid a flashback opens, the content it opens it from, and Samus as the room
//! places her. A caller carries each of them
//! from one frame to the next, saves and restores them, and may set each part at any value.

use serde::{Deserialize, Serialize};

use crate::save_files::SelectedWeapon;
use crate::{Buttons, Look, Position};

/// Spec: room start. Which flashback opens its room.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoomStart {
    /// The Zebes fight.
    Fight,
    /// The baby's discovery.
    Discovery,
}

/// Spec: room size. The grid's width and height, counted in 16 px cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GridSize {
    /// How many columns the grid has.
    pub columns: u16,
    /// How many rows the grid has.
    pub rows: u16,
}

/// The kind of block the room content gives a cell, carried as the content gives it.
///
/// The caller's room has more kinds of cell than the ways her motion meets them, so the kind is
/// the caller's own value, not how her motion answers it. What it means is the caller's; this
/// domain only places it, and a block's kind comes back exactly as it went in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlockKind(pub u16);

/// A room block: what one cell holds, its kind and its tile look.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomBlock {
    /// The cell's kind, as the room content gives it.
    pub kind: BlockKind,
    /// The tile the cell shows.
    pub look: Look,
}

/// A mark the block owner gives a cell that is not neutral. What it means is the block
/// owner's; this domain only keeps it or clears it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarkDetail(pub u16);

/// Spec: cell marks. How a cell meets Samus or a shot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CellMark {
    /// The room's default collision detail, with no response to a touch or a shot.
    Neutral,
    /// A response the block owner gives.
    Detailed(MarkDetail),
}

/// One backed cell of the room: its block and its mark.
///
/// A backed cell is one of the fixed number of cells the room keeps, whatever grid is open. A
/// grid cell is a cell of the open grid, at a column and row within its size. The grid's cells
/// are the first `columns × rows` backed cells; the backed cells past them are kept, but no grid
/// cell reads them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackedCell {
    /// Spec: collision cells. The block the cell holds.
    pub block: RoomBlock,
    /// Spec: cell marks. The cell's mark.
    pub mark: CellMark,
}

/// The room's collision grid: its size and every backed cell ([`BackedCell`]), row-major from
/// the top left.
///
/// The room keeps a fixed number of backed cells, at least as many as any grid it opens; the
/// grid's rows are read from the front of them, row `r` starting at backed cell `r × columns`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CollisionGrid {
    /// Spec: room size.
    pub size: GridSize,
    /// Every backed cell, row-major.
    pub cells: Vec<BackedCell>,
}

/// Spec: intro room content. A flashback's geometry: the size of the grid it opens and its
/// loaded cells, whole rows of that width from the room's top left.
///
/// The loaded cells may cover fewer rows than the grid has: the fight loads 16 by 14 cells
/// into a 16 by 16 grid.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntroRoomContent {
    /// The size of the grid the content opens, not of its loaded cells.
    pub grid_size: GridSize,
    /// The loaded cells, row-major.
    pub cells: Vec<RoomBlock>,
}

/// Spec: demo pad. The recorded controls' held and new presses.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DemoPad {
    /// The controls held.
    pub held: Buttons,
    /// The controls given a fresh press.
    pub pressed: Buttons,
}

impl DemoPad {
    /// No held and no new press.
    pub const NEUTRAL: Self = Self {
        held: Buttons(0),
        pressed: Buttons(0),
    };
}

/// Samus as an intro room places her: what the placement sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntroActor {
    /// Her centre.
    pub centre: Position,
    /// Her centre on the frame before.
    pub previous: Position,
    /// Her selected item, in the item owner's type.
    pub selection: SelectedWeapon,
    /// The demo's pad.
    pub pad: DemoPad,
}
