use serde::{Deserialize, Serialize};
use types::ContactBoxOffsets;

use super::look::SpriteLook;
use crate::budget::{Pieces, TooManyPieces};
use crate::piece::PieceOffset;
use crate::rejected::RenderContentError;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpritePiece {
    pub offset: PieceOffset,
    pub look: SpriteLook,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "FigureContent")]
pub struct SpriteFigure {
    pieces: Vec<SpritePiece>,
    #[serde(skip)]
    count: Pieces,
    contact_boxes: Vec<ContactBoxOffsets>,
}

impl SpriteFigure {
    pub const EMPTY: Self = Self {
        pieces: Vec::new(),
        count: Pieces(0),
        contact_boxes: Vec::new(),
    };

    #[must_use]
    pub fn new(pieces: Vec<SpritePiece>, contact_boxes: Vec<ContactBoxOffsets>) -> Option<Self> {
        Some(Self {
            count: piece_count(&pieces).ok()?,
            pieces,
            contact_boxes,
        })
    }

    #[must_use]
    pub const fn count(&self) -> Pieces {
        self.count
    }

    #[must_use]
    pub fn pieces(&self) -> &[SpritePiece] {
        &self.pieces
    }

    #[must_use]
    pub fn contact_boxes(&self) -> &[ContactBoxOffsets] {
        &self.contact_boxes
    }

    pub fn with_pieces(self, pieces: Vec<SpritePiece>) -> Result<Self, TooManyPieces> {
        Ok(Self {
            count: piece_count(&pieces)?,
            pieces,
            ..self
        })
    }
}

fn piece_count(pieces: &[SpritePiece]) -> Result<Pieces, TooManyPieces> {
    u16::try_from(pieces.len())
        .map(Pieces)
        .map_err(|_| TooManyPieces {
            count: pieces.len(),
        })
}

#[derive(Deserialize)]
#[serde(rename = "SpriteFigure")]
struct FigureContent {
    pieces: Vec<SpritePiece>,
    contact_boxes: Vec<ContactBoxOffsets>,
}

impl TryFrom<FigureContent> for SpriteFigure {
    type Error = RenderContentError;

    fn try_from(content: FigureContent) -> Result<Self, Self::Error> {
        Self::new(content.pieces, content.contact_boxes).ok_or(RenderContentError::FigureTooLarge)
    }
}
