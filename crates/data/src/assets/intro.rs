pub use types::intro::{StepAt, TextPlace};
pub use types::intro_rooms::GridSize;
use types::intro_rooms::{self, CellMark, IntroRoomContent, MarkDetail, RoomBlock};
pub use types::{Colour, Palette};
use types::{Flip, Look};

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
                .map(|block| room_block(block.word()))
                .collect::<Option<_>>()?,
        })
    }
}

#[must_use]
pub fn room_block(word: u16) -> Option<RoomBlock> {
    let block = crate::level::Block::new(word, 0);
    let flip = match (block.tile.x_flip, block.tile.y_flip) {
        (false, false) => Flip::None,
        (true, false) => Flip::Across,
        (false, true) => Flip::Down,
        (true, true) => Flip::Both,
    };
    Some(RoomBlock {
        kind: intro_rooms::BlockKind(u16::from(block.kind.nybble())),
        look: Look {
            picture: types::Picture::new(block.tile.number.0)?,
            flip,
        },
    })
}

#[must_use]
pub fn room_word(block: RoomBlock) -> Option<u16> {
    let nybble = u8::try_from(block.kind.0)
        .ok()
        .filter(|&kind| kind <= 0x0f)?;
    let (x_flip, y_flip) = match block.look.flip {
        Flip::None => (false, false),
        Flip::Across => (true, false),
        Flip::Down => (false, true),
        Flip::Both => (true, true),
    };
    let tile = crate::level::Tile {
        number: crate::level::TileNumber(block.look.picture.index()),
        x_flip,
        y_flip,
    };
    Some(
        crate::level::Block {
            kind: crate::level::BlockKind::new(nybble, 0),
            tile,
        }
        .word(),
    )
}

#[must_use]
pub fn cell_mark(bts: u8) -> CellMark {
    match bts {
        0 => CellMark::Neutral,
        detail => CellMark::Detailed(MarkDetail(u16::from(detail))),
    }
}

#[must_use]
pub fn mark_bts(mark: CellMark) -> Option<u8> {
    match mark {
        CellMark::Neutral => Some(0),
        CellMark::Detailed(MarkDetail(detail)) => u8::try_from(detail).ok().filter(|&bts| bts != 0),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomCells {
    pub fight: IntroRoom,
    pub discovery: IntroRoom,
}

#[cfg(test)]
mod tests;
