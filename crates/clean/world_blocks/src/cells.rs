//! The room's cells (spec §1): each one's kind, mark and look, held row by row from the top, each
//! row left to right (the room's reading order, `StandIns`, `PastTheEdges`); and how a step
//! writes a cell.

use types::room_cell::{CellKind, ReactingBody, ReactingKind, RoomCell};
use types::serde::{Deserialize, Serialize};
use types::{Cell, Look, Pair, Picture};

use crate::reactions::{Becomes, PatternCell};

/// The most cells a room holds: 12,800.
const MOST_CELLS: usize = 12_800;

/// The room's cells as they are saved, which load only through `RoomCells::new`.
#[derive(Deserialize)]
#[serde(crate = "types::serde", rename = "RoomCells")]
struct SavedRoomCells {
    /// How many cells across.
    width: u8,
    /// The cells, in the room's reading order.
    cells: Vec<RoomCell>,
}

/// The room's cells, in its reading order: 1 to 255 across, one or more rows down, at most 12,800
/// cells.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde", try_from = "SavedRoomCells")]
pub struct RoomCells {
    /// How many cells across, 1 to 255.
    width: u8,
    /// The cells, row by row from the top, each row left to right.
    cells: Vec<RoomCell>,
}

impl RoomCells {
    /// These `cells`, row by row from the top and `width` to a row, if the spec allows them: 1 or
    /// more to a row, one or more whole rows, and at most 12,800 cells.
    #[must_use]
    pub fn new(width: u8, cells: Vec<RoomCell>) -> Option<Self> {
        let rows_whole = cells.len().checked_rem(usize::from(width)) == Some(0);
        let allowed = rows_whole && !cells.is_empty() && cells.len() <= MOST_CELLS;
        allowed.then_some(Self { width, cells })
    }

    /// How many cells across.
    #[must_use]
    pub const fn width(&self) -> u8 {
        self.width
    }

    /// How many rows down.
    #[must_use]
    pub fn height(&self) -> usize {
        self.cells
            .len()
            .checked_div(usize::from(self.width))
            .unwrap_or_default()
    }

    /// The cells, in the room's reading order.
    #[must_use]
    pub fn cells(&self) -> &[RoomCell] {
        &self.cells
    }

    /// The cell at `at`, if it is the room's.
    #[must_use]
    pub fn get(&self, at: Cell) -> Option<&RoomCell> {
        self.cells.get(self.count_of(at)?)
    }

    /// The cell at `at` to change, if it is the room's.
    pub fn get_mut(&mut self, at: Cell) -> Option<&mut RoomCell> {
        let count = self.count_of(at)?;
        self.cells.get_mut(count)
    }

    /// `StandIns`: the count of the room's cell at `at` in its reading order, `y × width + x`;
    /// none for a cell past the room's edge.
    pub(crate) fn count_of(&self, at: Cell) -> Option<usize> {
        let x = usize::from(at.x);
        let width = usize::from(self.width);
        let count = usize::from(at.y).checked_mul(width)?.checked_add(x)?;
        (x < width && count < self.cells.len()).then_some(count)
    }

    /// The room's cell at `count` in its reading order, `(count mod width, count div width)`, if
    /// the room has that many cells.
    pub(crate) fn cell_at(&self, count: usize) -> Option<Cell> {
        if count >= self.cells.len() {
            return None;
        }
        let width = usize::from(self.width);
        Some(Pair {
            x: u16::try_from(count.checked_rem(width)?).ok()?,
            y: u16::try_from(count.checked_div(width)?).ok()?,
        })
    }
}

impl TryFrom<SavedRoomCells> for RoomCells {
    type Error = &'static str;

    fn try_from(saved: SavedRoomCells) -> Result<Self, Self::Error> {
        Self::new(saved.width, saved.cells)
            .ok_or("a room's cells are 1 or more to a row, one or more whole rows, at most 12,800")
    }
}

/// `PatternCells`: a pattern's cell writes `cell`: it takes the pattern's kind and look, and keeps
/// its mark; one that becomes a reacting block becomes it whatever it was.
pub const fn show(cell: &mut RoomCell, pattern: PatternCell) {
    cell.kind = match pattern.becomes {
        Becomes::Air => CellKind::Air,
        Becomes::Block(reacts_to) => CellKind::Reacting(ReactingKind {
            reacts_to,
            body: ReactingBody::Block,
        }),
        Becomes::StandIn(way) => CellKind::StandIn(way),
    };
    cell.look = pattern.look;
}

/// `Regrowing` (a quirk): `cell` grows back as the reacting kind its reaction remembers, with its
/// reaction's whole look, not the look it had before its start, so a hidden block shows itself
/// once it has grown back.
pub const fn regrow(cell: &mut RoomCell, kind: ReactingKind, whole_look: Option<Picture>) {
    cell.kind = CellKind::Reacting(kind);
    if let Some(picture) = whole_look {
        cell.look = Look::unflipped(picture);
    }
}

/// The plain cell of a reacting body, which reacts to nothing: `Solid` for a block, `Air` for
/// reacting air.
#[must_use]
pub const fn plain(body: ReactingBody) -> CellKind {
    match body {
        ReactingBody::Block => CellKind::Solid,
        ReactingBody::Air => CellKind::Air,
    }
}

/// The cell `by` cells from `cell`, if it is in the room's range of cells.
#[must_use]
pub fn offset(cell: Cell, by: Pair<i16>) -> Option<Cell> {
    Some(Pair {
        x: cell.x.checked_add_signed(by.x)?,
        y: cell.y.checked_add_signed(by.y)?,
    })
}
