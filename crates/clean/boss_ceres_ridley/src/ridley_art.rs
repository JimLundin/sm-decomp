//! The content Ridley's picture is put together from (imported, AF3): his tail's tip and link
//! figures, his wings, the baby, the door of his room and his body. Each figure is its pieces
//! in order; each piece has its offset from the figure's place, its size, its look and its own
//! palette. A body figure is its parts in order, each with its offset and its pieces.

use enum_map::{Enum, EnumMap};
use types::ceres_fight::WingBeat;
use types::{Pair, Side};

use crate::baby::BabyLook;
use crate::fight_picture::TailTipLook;
use crate::roar::RidleyLook;

/// The highest x word a piece stores: nine bits.
const LAST_X_WORD: u16 = 511;
/// The first x word that stands for a leftward offset: 256 stands for −256.
const FIRST_LEFTWARD_WORD: u16 = 256;
/// The x words span 512 values.
const X_WORDS: u16 = 512;
/// The highest piece palette.
const LAST_PIECE_PALETTE: u8 = 7;

/// The number of the tip's looks, 0 to 15 (`TailTipLook`).
pub const TIP_LOOKS: usize = 16;
/// The number of the wings' beats, 0 to 9 (`WingBeat`).
pub const WING_BEATS: usize = 10;

/// A piece's x offset from its figure's place as the content stores it: a word from 0 to
/// 511, holding the offsets 0 to 255 as themselves and −256 to −1 as 256 to 511.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PieceX(u16);

impl PieceX {
    /// The offset this stored word holds, or none past 511.
    #[must_use]
    pub const fn new(word: u16) -> Option<Self> {
        if word <= LAST_X_WORD {
            Some(Self(word))
        } else {
            None
        }
    }

    /// The stored word, 0 to 511 (`BodyParts` reads it for the carry).
    #[must_use]
    pub const fn word(self) -> u16 {
        self.0
    }

    /// The offset it holds, −256 to 255.
    #[must_use]
    pub const fn offset(self) -> i16 {
        if self.0 < FIRST_LEFTWARD_WORD {
            self.0.cast_signed()
        } else {
            self.0.wrapping_sub(X_WORDS).cast_signed()
        }
    }
}

/// A piece's size: content, passed through to the sprite table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PieceSize {
    /// The small size.
    Small,
    /// The large size.
    Large,
}

/// One of the screen's eight palettes for pieces, 0 to 7.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PiecePalette(u8);

impl PiecePalette {
    /// `PartPalettes`: the hurt palette.
    pub const HURT: Self = Self(0);
    /// `PartPalettes`: the `Own` palette of the door of his room (`TheDoorsColours`).
    pub const HIS_DOOR: Self = Self(2);
    /// `PartPalettes`: the palette he is drawn in, which the doors share with him (the `Doors`
    /// palette of `TheDoorsColours`).
    pub const HIS: Self = Self(7);

    /// Piece palette `number`, or none past 7.
    #[must_use]
    pub const fn new(number: u8) -> Option<Self> {
        if number <= LAST_PIECE_PALETTE {
            Some(Self(number))
        } else {
            None
        }
    }

    /// Its number, 0 to 7.
    #[must_use]
    pub const fn number(self) -> u8 {
        self.0
    }
}

/// A piece of a figure, as the content holds it. `L` is the piece's look (its tile, flips and
/// priority) in the caller's form, passed through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArtPiece<L> {
    /// Its x offset from the figure's place.
    pub x: PieceX,
    /// Its y offset from the figure's place, −128 to 127.
    pub y: i8,
    /// Its size.
    pub size: PieceSize,
    /// Its look.
    pub look: L,
    /// Its own palette, which the baby's draw keeps (`PartPalettes`).
    pub palette: PiecePalette,
}

/// A figure: its pieces in order.
pub type ArtFigure<'a, L> = &'a [ArtPiece<L>];

/// A part of his body's figure: its offset from the body's place and its pieces in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BodyPart<'a, L> {
    /// Its offset from the body's place, px.
    pub offset: Pair<i16>,
    /// Its pieces in order.
    pub pieces: ArtFigure<'a, L>,
}

/// Spec: `TailFigures`. The figures of his tail's links, thicker toward his body. Listed
/// alphabetically; the order means nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum)]
pub enum LinkFigure {
    /// The two links next to his body.
    Base,
    /// The two links in the middle.
    Middle,
    /// The two links next to the tip.
    Outer,
}

/// The wings' figures, by facing and beat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WingFigures<'a, L> {
    /// Facing left, beat 0 to 9.
    pub left: [ArtFigure<'a, L>; WING_BEATS],
    /// Facing right, beat 0 to 9.
    pub right: [ArtFigure<'a, L>; WING_BEATS],
}

/// Spec: `TailFigures`, `BodyParts`. Every figure of his picture: the content.
#[derive(Clone, Copy, Debug)]
pub struct RidleyArt<'a, L> {
    /// The tip's figures, by its look 0 to 15.
    pub tips: [ArtFigure<'a, L>; TIP_LOOKS],
    /// The links' figures.
    pub links: EnumMap<LinkFigure, ArtFigure<'a, L>>,
    /// The wings' figures.
    pub wings: WingFigures<'a, L>,
    /// The baby's figures, by its look.
    pub babies: EnumMap<BabyLook, ArtFigure<'a, L>>,
    /// The door of his room, shut.
    pub door: ArtFigure<'a, L>,
    /// His body's figures, by his look: parts in order.
    pub bodies: EnumMap<RidleyLook, &'a [BodyPart<'a, L>]>,
}

/// Which figure a draw of his picture shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PictureFigure {
    /// The tail's tip, by its look.
    Tip(TailTipLook),
    /// A link of the tail.
    Link(LinkFigure),
    /// The wings, by facing and beat.
    Wings {
        /// The way they face.
        facing: Side,
        /// Their beat.
        beat: WingBeat,
    },
    /// The baby, by its look.
    Baby(BabyLook),
    /// The door of his room, shut.
    Door,
    /// His body, by his look.
    Body(RidleyLook),
}

impl<'a, L> RidleyArt<'a, L> {
    /// The pieces of a figure, in order. His body's figure is parts, not pieces: it has none
    /// here (`RidleyArt::body`).
    #[must_use]
    pub fn pieces(&self, figure: PictureFigure) -> ArtFigure<'a, L> {
        match figure {
            PictureFigure::Tip(look) => self.tips.get(usize::from(look.get())),
            PictureFigure::Link(link) => Some(&self.links[link]),
            PictureFigure::Wings { facing, beat } => {
                let beats = match facing {
                    Side::Left => &self.wings.left,
                    Side::Right => &self.wings.right,
                };
                beats.get(usize::from(beat.get()))
            }
            PictureFigure::Baby(look) => Some(&self.babies[look]),
            PictureFigure::Door => Some(&self.door),
            PictureFigure::Body(_) => None,
        }
        .copied()
        .unwrap_or_default()
    }

    /// His body's figure for his look: its parts in order.
    #[must_use]
    pub fn body(&self, look: RidleyLook) -> &'a [BodyPart<'a, L>] {
        self.bodies[look]
    }
}
