use serde::{Deserialize, Serialize};
use types::ContactBoxOffsets;

use super::look::SpriteLook;
use crate::budget::TooManyPieces;
use crate::piece::PieceOffset;

const MOST_PIECES: usize = 65_535;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpritePiece {
    pub offset: PieceOffset,
    pub look: SpriteLook,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "FigureContent")]
pub struct SpriteFigure {
    pieces: Vec<SpritePiece>,
    contact_boxes: Vec<ContactBoxOffsets>,
}

impl SpriteFigure {
    pub const EMPTY: Self = Self {
        pieces: Vec::new(),
        contact_boxes: Vec::new(),
    };

    #[must_use]
    pub fn new(pieces: Vec<SpritePiece>, contact_boxes: Vec<ContactBoxOffsets>) -> Option<Self> {
        check_count(&pieces).ok()?;
        Some(Self {
            pieces,
            contact_boxes,
        })
    }

    #[must_use]
    pub fn pieces(&self) -> &[SpritePiece] {
        &self.pieces
    }

    #[must_use]
    pub fn contact_boxes(&self) -> &[ContactBoxOffsets] {
        &self.contact_boxes
    }

    pub fn replace_pieces(&mut self, pieces: Vec<SpritePiece>) -> Result<(), TooManyPieces> {
        check_count(&pieces)?;
        self.pieces = pieces;
        Ok(())
    }
}

const fn check_count(pieces: &[SpritePiece]) -> Result<(), TooManyPieces> {
    if pieces.len() <= MOST_PIECES {
        Ok(())
    } else {
        Err(TooManyPieces)
    }
}

#[derive(Deserialize)]
#[serde(rename = "SpriteFigure")]
struct FigureContent {
    pieces: Vec<SpritePiece>,
    contact_boxes: Vec<ContactBoxOffsets>,
}

impl TryFrom<FigureContent> for SpriteFigure {
    type Error = &'static str;

    fn try_from(content: FigureContent) -> Result<Self, Self::Error> {
        Self::new(content.pieces, content.contact_boxes)
            .ok_or("a figure holds at most 65,535 pieces")
    }
}
