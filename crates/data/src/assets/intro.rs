pub use types::intro::{StepAt, TextPlace};
pub use types::intro_rooms::GridSize;
use types::intro_rooms::IntroRoomContent;
use types::room_cell::{Mark, RoomCell};
pub use types::{Colour, Palette};

use crate::level::cell;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Picture {
    EyesOpen,
    EyesHalfOpen,
    EyesClosed,
    EyesStaring,
    BabyFirst,
    DeliveryFirst,
    DeliverySecond,
    DeliveryThird,
    BabySecond,
    BabyThird,
    Caret,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shows {
    Nothing,
    Picture(Picture),
    Letter { glyph: char, at: TextPlace },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    PageFive,
    PageFour,
    WaitForDelivery,
    WaitForExamination,
    WaitForPress,
    WaitForPressThenFight,
    WaitForDiscovery,
    CaretBlinks,
    Finish,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Show { shows: Shows, hold: u16 },
    Back(usize),
    Repeat { from: usize, times: u16 },
    Cue(Cue),
    End,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DissolveSets {
    pub dims: Vec<u8>,
    pub brightens: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scene {
    pub page_one: Vec<Step>,
    pub page_two: Vec<Step>,
    pub page_three: Vec<Step>,
    pub page_four: Vec<Step>,
    pub page_five: Vec<Step>,
    pub page_six: Vec<Step>,
    pub eyes_blinking: Vec<Step>,
    pub eyes_staring: Vec<Step>,
    pub baby: Vec<Step>,
    pub delivery: Vec<Step>,
    pub caret_steady: Vec<Step>,
    pub caret_blinking: Vec<Step>,
    pub full: Palette,
    pub into_fight: DissolveSets,
    pub out_of_fight: DissolveSets,
    pub to_scene: DissolveSets,
    pub to_text: DissolveSets,
    pub text: Vec<u8>,
    pub caret_colours: Vec<(u8, Colour)>,
    pub caret_home: [u16; 2],
}

pub const BACKED_CELLS: usize = 512;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IntroRoom {
    pub size: GridSize,
    pub cells: Vec<crate::level::Block>,
}

impl IntroRoom {
    #[must_use]
    pub fn content(&self) -> Option<IntroRoomContent> {
        Some(IntroRoomContent {
            grid_size: self.size,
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
