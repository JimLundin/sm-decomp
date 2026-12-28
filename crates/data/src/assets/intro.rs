pub use render::Palette;
use render::sprite::{SpriteColourRow, SpriteFigure};
pub use rooms::intro_rooms::state::GridSize;
use rooms::intro_rooms::state::{CollisionGrid, RoomStart};
use types::room_cell::{Mark, RoomCell};

use crate::level::cell;

pub type Scene = super::Scene<scenes::intro::IntroContent, SpriteFigure>;

pub const CARET_COLOUR_ROW: SpriteColourRow = SpriteColourRow::of::<6>();

pub const BACKED_CELLS: usize = 512;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct IntroRoom {
    pub size: GridSize,
    pub cells: Vec<crate::level::Block>,
}

impl IntroRoom {
    #[must_use]
    pub fn has_fitting_grid(&self) -> bool {
        let columns = usize::from(self.size.columns);
        columns != 0
            && self.cells.len().is_multiple_of(columns)
            && self.cells.len() <= columns.saturating_mul(usize::from(self.size.rows))
            && self.cells.len() <= BACKED_CELLS
    }

    fn validate(&self, start: RoomStart) -> Result<(), super::InvalidContent> {
        if self.has_fitting_grid() && self.content().is_some() {
            Ok(())
        } else {
            Err(super::InvalidContent::IntroRoom(start))
        }
    }

    #[must_use]
    pub fn content(&self) -> Option<CollisionGrid> {
        Some(CollisionGrid {
            size: self.size,
            cells: self
                .cells
                .iter()
                .map(|&block| loaded_cell(block, 0))
                .collect::<Option<Vec<RoomCell>>>()?,
        })
    }
}

#[must_use]
pub fn loaded_cell(block: crate::level::Block, mark: u8) -> Option<RoomCell> {
    Some(RoomCell {
        kind: cell::cell_kind(block.kind),
        look: cell::look(block.tile)?,
        mark: Mark::Number(mark),
    })
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RoomCells {
    pub fight: IntroRoom,
    pub discovery: IntroRoom,
}

impl RoomCells {
    pub(crate) fn validate(&self) -> Result<(), super::InvalidContent> {
        self.fight.validate(RoomStart::Fight)?;
        self.discovery.validate(RoomStart::Discovery)
    }
}

#[cfg(test)]
mod tests;
