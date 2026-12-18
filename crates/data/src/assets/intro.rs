use render::sprite::{SpriteColourRow, SpriteFigure};
pub use render::{Colour, Palette};
use rooms::intro_rooms::state::CollisionGrid;
pub use rooms::intro_rooms::state::GridSize;
use scenes::intro::state::Script;
use types::room_cell::{Mark, RoomCell};

use crate::level::cell;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DissolveSets {
    pub dims: Vec<u8>,
    pub brightens: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scene {
    pub page_one: Script,
    pub page_two: Script,
    pub page_three: Script,
    pub page_four: Script,
    pub page_five: Script,
    pub page_six: Script,
    pub eyes_blinking: Script,
    pub eyes_staring: Script,
    pub baby: Script,
    pub delivery: Script,
    pub caret_steady: Script,
    pub caret_blinking: Script,
    pub full: Palette,
    pub into_fight: DissolveSets,
    pub out_of_fight: DissolveSets,
    pub to_scene: DissolveSets,
    pub to_text: DissolveSets,
    pub text: Vec<u8>,
    pub caret_colours: Vec<(u8, Colour)>,
    pub caret_figure: SpriteFigure,
    pub caret_home: [u16; 2],
}

pub const CARET_COLOUR_ROW: SpriteColourRow =
    SpriteColourRow::new(6).expect("the caret colour row is in range");

pub const BACKED_CELLS: usize = 512;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IntroRoom {
    pub size: GridSize,
    pub cells: Vec<crate::level::Block>,
}

impl IntroRoom {
    #[must_use]
    pub fn content(&self) -> Option<CollisionGrid> {
        Some(CollisionGrid {
            size: self.size,
            cells: self
                .cells
                .iter()
                .map(|block| loaded_cell(*block, 0))
                .collect::<Option<_>>()?,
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomCells {
    pub fight: IntroRoom,
    pub discovery: IntroRoom,
}

#[cfg(test)]
mod tests;
