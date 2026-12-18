use serde::{Deserialize, Serialize};
use types::Flip;

use super::look::{SpriteColourRow, SpriteLook, SpritePicture, SpritePriority, SpriteSize};
use crate::piece::PieceOffset;

const MOST_PIECES: usize = 65_535;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpritePiece {
    pub offset: PieceOffset,
    pub size: SpriteSize,
    pub picture: SpritePicture,
    pub colour_row: SpriteColourRow,
    pub priority: SpritePriority,
    pub flip: Flip,
}

impl SpritePiece {
    #[must_use]
    pub const fn look(&self) -> SpriteLook {
        SpriteLook {
            size: self.size,
            picture: self.picture,
            colour_row: self.colour_row,
            priority: self.priority,
            flip: self.flip,
        }
    }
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
        Self::new(pieces).ok_or("a figure holds at most 65,535 pieces")
    }
}

impl From<SpriteFigure> for Vec<SpritePiece> {
    fn from(figure: SpriteFigure) -> Self {
        figure.0
    }
}
