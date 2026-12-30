use render::budget::Placing;
use render::piece::PieceOffset;
use render::sprite::{SpriteDrawRequest, SpriteFigure, SpriteLayer, SpritePiece};
use types::Pair;

use crate::appearance::body::{BodyDraw, ScreenPiece};

const PLANE_ORIGIN: Pair<i16> = Pair { x: 0, y: 0 };

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BodySpriteGroup {
    placing: Placing,
    figure: SpriteFigure,
}

impl BodySpriteGroup {
    #[must_use]
    pub fn request(&self) -> SpriteDrawRequest {
        SpriteDrawRequest::unclipped(
            SpriteLayer::Samus,
            self.figure.clone(),
            PLANE_ORIGIN,
            self.placing,
        )
    }
}

impl BodyDraw {
    #[must_use]
    pub fn sprite_group(&self) -> Option<BodySpriteGroup> {
        let pieces = self.pieces.iter().map(sprite_piece).collect();
        Some(BodySpriteGroup {
            placing: self.placing,
            figure: SpriteFigure::new(pieces, Vec::new())?,
        })
    }
}

const fn sprite_piece(piece: &ScreenPiece) -> SpritePiece {
    SpritePiece {
        offset: PieceOffset::from_plane(piece.position.x, piece.position.y),
        look: piece.style,
    }
}
