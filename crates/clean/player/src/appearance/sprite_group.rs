use render::budget::Placing;
use render::piece::PieceOffset;
use render::sprite::{
    SpriteColourRow, SpriteDrawRequest, SpriteFigure, SpriteLayer, SpriteLook, SpritePicture,
    SpritePiece, SpritePriority, SpriteSize,
};
use types::Pair;

use crate::appearance::art::ObjectSize;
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

fn sprite_piece(piece: &ScreenPiece) -> SpritePiece {
    let style = piece.style;
    SpritePiece {
        offset: PieceOffset::from_plane(piece.position.x, piece.position.y),
        look: SpriteLook {
            size: sprite_size(style.size),
            picture: SpritePicture::from_wrapped(style.tile),
            colour_row: SpriteColourRow::from_wrapped(u16::from(style.palette)),
            priority: SpritePriority::from_wrapped(u16::from(style.priority)),
            flip: style.flip,
        },
    }
}

const fn sprite_size(size: ObjectSize) -> SpriteSize {
    match size {
        ObjectSize::Small => SpriteSize::Small,
        ObjectSize::Large => SpriteSize::Large,
    }
}
