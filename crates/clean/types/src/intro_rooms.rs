//! The intro's playable rooms (world-intro-rooms).
//!
//! The collision grid a flashback opens, the content it opens it from, and Samus as the room
//! places her. A caller carries each of them
//! from one frame to the next, saves and restores them, and may set each part at any value.

use serde::{Deserialize, Serialize};

use crate::save_files::SelectedWeapon;
use crate::{Block, Buttons, Look, Position};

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

/// A room block: what one cell of the grid is, its kind and its tile look.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomBlock {
    /// How the cell meets her motion.
    pub kind: Block,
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
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackedCell {
    /// Spec: collision cells. The block the cell holds.
    pub block: RoomBlock,
    /// Spec: cell marks. The cell's mark.
    pub mark: CellMark,
}

/// The room's collision grid: its size and every backed cell, row-major from the top left.
///
/// The room keeps a fixed number of backed cells, at least as many as any grid it opens; the
/// grid's rows are read from the front of them, row `r` starting at cell `r × columns`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CollisionGrid {
    /// Spec: room size.
    pub size: GridSize,
    /// Every backed cell, row-major.
    pub cells: Vec<BackedCell>,
}

/// Spec: intro room content. A flashback's geometry: the grid's size and its loaded cells,
/// whole rows of that width from the room's top left.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntroRoomContent {
    /// The size the grid takes.
    pub size: GridSize,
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
