use serde::{Deserialize, Serialize};
use types::bounded::Bounded;
use types::{Flip, bounded_quantity};

use crate::piece::PieceOffset;

const LAST_PICTURE: u16 = 511;
const LAST_COLOUR_ROW: u16 = 7;
const LAST_PRIORITY: u16 = 3;
const MOST_PIECES: usize = 65_535;

bounded_quantity! {
    pub struct SpritePicture(Bounded<u16, 0, LAST_PICTURE>) as u16;
}

impl SpritePicture {
    pub const FIRST: Self = Self(Bounded::LOWEST);
}

bounded_quantity! {
    pub struct SpriteColourRow(Bounded<u8, 0, LAST_COLOUR_ROW>) as u8;
}

impl SpriteColourRow {
    pub const FIRST: Self = Self(Bounded::LOWEST);
}

bounded_quantity! {
    pub struct SpritePriority(Bounded<u8, 0, LAST_PRIORITY>) as u8;
}

impl SpritePriority {
    pub const BEHIND_ALL: Self = Self(Bounded::LOWEST);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SpriteSize {
    Small,
    Large,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpritePiece {
    pub offset: PieceOffset,
    pub size: SpriteSize,
    pub picture: SpritePicture,
    pub colour_row: SpriteColourRow,
    pub priority: SpritePriority,
    pub flip: Flip,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Vec<SpritePiece>", into = "Vec<SpritePiece>")]
pub struct SpriteFigure(Vec<SpritePiece>);

impl SpriteFigure {
    pub const EMPTY: Self = Self(Vec::new());

    #[must_use]
    pub fn new(pieces: Vec<SpritePiece>) -> Option<Self> {
        if pieces.len() <= MOST_PIECES {
            Some(Self(pieces))
        } else {
            None
        }
    }

    #[must_use]
    pub fn pieces(&self) -> &[SpritePiece] {
        &self.0
    }
}

impl TryFrom<Vec<SpritePiece>> for SpriteFigure {
    type Error = &'static str;

    fn try_from(pieces: Vec<SpritePiece>) -> Result<Self, Self::Error> {
        let Some(figure) = Self::new(pieces) else {
            return Err("a figure holds at most 65,535 pieces");
        };
        Ok(figure)
    }
}

impl From<SpriteFigure> for Vec<SpritePiece> {
    fn from(figure: SpriteFigure) -> Self {
        figure.0
    }
}
