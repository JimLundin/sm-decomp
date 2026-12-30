use core::num::{NonZeroU8, NonZeroUsize};

use crate::block_program::{Becomes, PatternCell};
use serde::{Deserialize, Serialize};
use types::room_cell::{CellKind, Mark, ReactingBody, ReactingKind, RoomCell};
use types::{Cell, Look, Pair, Picture};

const MOST_CELLS: usize = 12_800;

#[derive(Deserialize)]
#[serde(rename = "RoomCells")]
struct SavedRoomCells {
    width: u8,
    cells: Vec<RoomCell>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlacedCell<'cells> {
    pub at: Cell,
    pub cell: &'cells RoomCell,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "SavedRoomCells")]
pub struct RoomCells {
    width: NonZeroU8,
    cells: Vec<RoomCell>,
}

impl RoomCells {
    #[must_use]
    pub fn new(columns: u8, cells: Vec<RoomCell>) -> Option<Self> {
        let width = NonZeroU8::new(columns)?;
        if cells.len().is_multiple_of(usize::from(width.get()))
            && !cells.is_empty()
            && cells.len() <= MOST_CELLS
        {
            Some(Self { width, cells })
        } else {
            None
        }
    }

    #[must_use]
    pub const fn width(&self) -> u8 {
        self.width.get()
    }

    #[must_use]
    pub fn height(&self) -> usize {
        self.cells.len() / NonZeroUsize::from(self.width)
    }

    #[must_use]
    pub fn cells(&self) -> &[RoomCell] {
        &self.cells
    }

    #[must_use]
    pub fn get(&self, at: Cell) -> Option<&RoomCell> {
        self.cells.get(self.count_of(at)?)
    }

    pub fn get_mut(&mut self, at: Cell) -> Option<&mut RoomCell> {
        let count = self.count_of(at)?;
        self.cells.get_mut(count)
    }

    pub fn replace(&mut self, at: Cell, cell: RoomCell) -> Option<RoomCell> {
        let count = self.count_of(at)?;
        self.cells
            .get_mut(count)
            .map(|slot| core::mem::replace(slot, cell))
    }

    pub(crate) fn remark(&mut self, at: Cell, kind: CellKind, mark: Mark) {
        if let Some(look) = self.get(at).map(|cell| cell.look) {
            let _ = self.replace(at, RoomCell { kind, mark, look });
        }
    }

    pub fn iter_cells(&self) -> impl Iterator<Item = PlacedCell<'_>> {
        self.cells
            .iter()
            .enumerate()
            .filter_map(|(count, cell)| self.cell_at(count).map(|at| PlacedCell { at, cell }))
    }

    pub(crate) fn count_of(&self, at: Cell) -> Option<usize> {
        let x = usize::from(at.x);
        let width = usize::from(self.width.get());
        let count = usize::from(at.y).checked_mul(width)?.checked_add(x)?;
        if x < width && count < self.cells.len() {
            Some(count)
        } else {
            None
        }
    }

    #[must_use]
    pub fn cell_at(&self, count: usize) -> Option<Cell> {
        if count >= self.cells.len() {
            None
        } else {
            let width = NonZeroUsize::from(self.width);
            Some(Pair {
                x: u16::try_from(count % width).ok()?,
                y: u16::try_from(count / width).ok()?,
            })
        }
    }
}

const CELLS_REFUSAL: &str =
    "a room's cells are 1 or more to a row, one or more whole rows, at most 12,800";

impl TryFrom<SavedRoomCells> for RoomCells {
    type Error = String;

    fn try_from(saved: SavedRoomCells) -> Result<Self, Self::Error> {
        Self::new(saved.width, saved.cells).ok_or_else(|| CELLS_REFUSAL.to_owned())
    }
}

struct CellSurface {
    kind: CellKind,
    look: Look,
}

impl CellSurface {
    const fn apply(self, cell: &mut RoomCell) {
        Self {
            kind: cell.kind,
            look: cell.look,
        } = self;
    }
}

pub(crate) const fn show(cell: &mut RoomCell, pattern: PatternCell) {
    CellSurface {
        kind: match pattern.becomes {
            Becomes::Air => CellKind::Air,
            Becomes::Block(reacts_to) => CellKind::Reacting(ReactingKind {
                reacts_to,
                body: ReactingBody::Block,
            }),
            Becomes::StandIn(way) => CellKind::StandIn(way),
        },
        look: pattern.look,
    }
    .apply(cell);
}

pub(crate) const fn regrow(cell: &mut RoomCell, kind: ReactingKind, whole_look: Option<Picture>) {
    resurface(cell, CellKind::Reacting(kind), whole_look);
}

pub(crate) const fn resurface(cell: &mut RoomCell, kind: CellKind, whole_look: Option<Picture>) {
    match whole_look {
        Some(picture) => CellSurface {
            kind,
            look: Look::unflipped(picture),
        }
        .apply(cell),
        None => CellSurface {
            kind,
            look: cell.look,
        }
        .apply(cell),
    }
}

#[must_use]
pub(crate) const fn plain(body: ReactingBody) -> CellKind {
    match body {
        ReactingBody::Block => CellKind::Solid,
        ReactingBody::Air => CellKind::Air,
    }
}

#[must_use]
pub(crate) fn offset(cell: Cell, by: Pair<i16>) -> Option<Cell> {
    Some(Pair {
        x: cell.x.checked_add_signed(by.x)?,
        y: cell.y.checked_add_signed(by.y)?,
    })
}
