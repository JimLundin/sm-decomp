//! The intro's scenes in its own format (docs/architecture/assets.md).
//!
//! Page scripts, the colours their dissolves head for and move, and the caret's colours and home.
//!
//! A script is a timeline of steps, each showing a picture, a letter or nothing for its frames,
//! or going back, repeating a stretch, or handing the scene a cue. The pictures are named by
//! what they show; how they look is the platform's.

pub use types::intro::{StepAt, TextPlace};
pub use types::intro_rooms::GridSize;
use types::intro_rooms::{self, CellMark, IntroRoomContent, MarkDetail, RoomBlock};
pub use types::{Colour, Palette};
use types::{Flip, Look};

/// A picture a script shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Picture {
    /// Samus's eyes, open.
    EyesOpen,
    /// Samus's eyes, half open.
    EyesHalfOpen,
    /// Samus's eyes, closed.
    EyesClosed,
    /// Samus's eyes, staring.
    EyesStaring,
    /// The baby, its first frame.
    BabyFirst,
    /// Delivery baby, first picture.
    DeliveryFirst,
    /// Delivery baby, second picture.
    DeliverySecond,
    /// Delivery baby, third picture.
    DeliveryThird,
    /// The baby, its second frame.
    BabySecond,
    /// The baby, its third frame.
    BabyThird,
    /// The text's caret.
    Caret,
}

/// What a step shows while it holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shows {
    /// Nothing.
    Nothing,
    /// A picture.
    Picture(Picture),
    /// A letter of a page, typed at its place as the step begins.
    Letter {
        /// The letter; a space is a letter too.
        glyph: char,
        /// Its place on the text layer.
        at: TextPlace,
    },
}

/// A cue a script hands the scene.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    /// The baby's: page 5 begins.
    PageFive,
    /// The delivery baby signals page 4.
    PageFour,
    /// Page 3 waits for the delivery.
    WaitForDelivery,
    /// Page 4 waits for the examination.
    WaitForExamination,
    /// Page 5's end: the game waits for a press.
    WaitForPress,
    /// Page 1's end: the game waits for the press that starts the battle on Zebes.
    WaitForPressThenFight,
    /// Page 2 waits for the press that starts the discovery.
    WaitForDiscovery,
    /// The caret starts to blink.
    CaretBlinks,
    /// Page 6's end: the picture fades out.
    Finish,
}

/// One step of a script.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Show this for `hold` frames.
    Show {
        /// What shows.
        shows: Shows,
        /// For how many frames.
        hold: u16,
    },
    /// Go back to this step.
    Back(usize),
    /// Play the stretch from step `from` to here `times` times in all, then go on.
    Repeat {
        /// The stretch's first step.
        from: usize,
        /// The times it plays in all.
        times: u16,
    },
    /// Hand the scene this cue and go on.
    Cue(Cue),
    /// The script ends.
    End,
}

/// A dissolve's colours, by index: those that dim to black and those that brighten from it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DissolveSets {
    /// The colours that dim.
    pub dims: Vec<u8>,
    /// The colours that brighten.
    pub brightens: Vec<u8>,
}

/// The intro’s opening, flashback and last pages.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scene {
    /// Page 1's letters, places and holds, and its cue.
    pub page_one: Vec<Step>,
    /// Page 2's letters, places, holds and cue.
    pub page_two: Vec<Step>,
    /// Page 3.
    pub page_three: Vec<Step>,
    /// Page 4.
    pub page_four: Vec<Step>,
    /// Page 5's letters, places and holds, and its cues.
    pub page_five: Vec<Step>,
    /// Page 6's.
    pub page_six: Vec<Step>,
    /// Samus's eyes as they blink, through page 5.
    pub eyes_blinking: Vec<Step>,
    /// Samus's eyes from page 6 on.
    pub eyes_staring: Vec<Step>,
    /// The baby being examined.
    pub baby: Vec<Step>,
    /// The delivery baby.
    pub delivery: Vec<Step>,
    /// The caret while a page is typed.
    pub caret_steady: Vec<Step>,
    /// The caret while a page waits.
    pub caret_blinking: Vec<Step>,
    /// The scene's 256 colours at their full.
    pub full: Palette,
    /// The dissolve into the fight.
    pub into_fight: DissolveSets,
    /// The dissolve back to page 2.
    pub out_of_fight: DissolveSets,
    /// The dissolve from page 4's text to the picture.
    pub to_scene: DissolveSets,
    /// The dissolve from the picture to page 5's text.
    pub to_text: DissolveSets,
    /// The text's colours, which start black as page 5 begins.
    pub text: Vec<u8>,
    /// The caret colours restored when delivery or examination returns to text, by index.
    pub caret_colours: Vec<(u8, Colour)>,
    /// The caret's place as a page begins, px: x and y.
    pub caret_home: [u16; 2],
}

/// The backed cells an intro room keeps: no room loads more cells than these.
pub const BACKED_CELLS: usize = 512;

/// One playable room's content: its grid size and its loaded cells.
///
/// The cells are whole rows of the grid's width from the top left, no more rows than its height.
/// Both loads have neutral cell marks in their source content.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IntroRoom {
    /// The grid's width and height in cells.
    pub size: GridSize,
    /// The loaded cells, row-major.
    pub cells: Vec<crate::level::Block>,
}

impl IntroRoom {
    /// The room's content as the room model opens it, if every loaded cell has a look.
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

/// The room block a level data word holds: the word's block type, carried as it is, and its
/// look.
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

/// The level data word of a room block, if its kind is a block type.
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

/// The cell mark a BTS byte holds: a zero byte is the neutral mark.
#[must_use]
pub fn cell_mark(bts: u8) -> CellMark {
    match bts {
        0 => CellMark::Neutral,
        detail => CellMark::Detailed(MarkDetail(u16::from(detail))),
    }
}

/// The BTS byte of a cell mark, if it fits one.
#[must_use]
pub fn mark_bts(mark: CellMark) -> Option<u8> {
    match mark {
        CellMark::Neutral => Some(0),
        CellMark::Detailed(MarkDetail(detail)) => u8::try_from(detail).ok().filter(|&bts| bts != 0),
    }
}

/// Collision content imported for the intro's two playable rooms.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomCells {
    /// The Zebes fight.
    pub fight: IntroRoom,
    /// The discovery.
    pub discovery: IntroRoom,
}

#[cfg(test)]
mod tests {
    use super::{cell_mark, mark_bts, room_block, room_word};

    #[test]
    fn every_cell_word_and_mark_byte_comes_back_unchanged() {
        for word in 0..=u16::MAX {
            assert_eq!(room_block(word).and_then(room_word), Some(word));
        }
        for bts in 0..=u8::MAX {
            assert_eq!(mark_bts(cell_mark(bts)), Some(bts));
        }
    }
}
