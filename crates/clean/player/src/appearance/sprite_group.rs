use render::budget::Placing;
use render::piece::PieceOffset;
use render::sprite::{
    SpriteClip, SpriteColourRow, SpriteColours, SpriteDrawRequest, SpriteFigure, SpriteLayer,
    SpritePicture, SpritePiece, SpritePriority, SpriteRank, SpriteSize,
};
use types::{Flip, Pair};

use crate::appearance::body::{BodyDraw, ScreenPiece};
use crate::appearance::elevator::ObjectSize;

const SPRITE_PICTURES: u16 = 512;
const SPRITE_COLOUR_ROWS: u8 = 8;
const SPRITE_PRIORITIES: u8 = 4;
const PLANE_COLUMNS: i16 = 512;
const HALF_PLANE_COLUMNS: i16 = 256;
const PLANE_ORIGIN: Pair<i16> = Pair { x: 0, y: 0 };

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BodySpriteGroup {
    placing: Placing,
    figure: SpriteFigure,
}

impl BodySpriteGroup {
    #[must_use]
    pub const fn request(&self) -> SpriteDrawRequest<'_> {
        SpriteDrawRequest {
            layer: SpriteLayer::Samus,
            rank: SpriteRank::of::<0>(),
            figure: &self.figure,
            place: PLANE_ORIGIN,
            colours: SpriteColours::Own,
            art_base: SpritePicture::FIRST,
            placing: self.placing,
            clip: SpriteClip::Wraps,
            window: None,
        }
    }
}

impl BodyDraw {
    #[must_use]
    pub fn sprite_group(&self) -> Option<BodySpriteGroup> {
        let pieces = self
            .pieces
            .iter()
            .map(sprite_piece)
            .collect::<Option<_>>()?;
        Some(BodySpriteGroup {
            placing: self.placing,
            figure: SpriteFigure::new(pieces)?,
        })
    }
}

fn sprite_piece(piece: &ScreenPiece) -> Option<SpritePiece> {
    let style = piece.style;
    Some(SpritePiece {
        offset: plane_offset(piece.position)?,
        size: sprite_size(style.size),
        picture: SpritePicture::new(style.tile.rem_euclid(SPRITE_PICTURES))?,
        colour_row: SpriteColourRow::new(style.palette.rem_euclid(SPRITE_COLOUR_ROWS))?,
        priority: SpritePriority::new(style.priority.rem_euclid(SPRITE_PRIORITIES))?,
        flip: Flip::from_axes(style.flips),
    })
}

const fn plane_offset(position: Pair<i16>) -> Option<PieceOffset> {
    let column = position
        .x
        .wrapping_add(HALF_PLANE_COLUMNS)
        .rem_euclid(PLANE_COLUMNS)
        .wrapping_sub(HALF_PLANE_COLUMNS);
    let [row, _] = position.y.to_le_bytes();
    PieceOffset::new(column, row.cast_signed())
}

const fn sprite_size(size: ObjectSize) -> SpriteSize {
    match size {
        ObjectSize::Small => SpriteSize::Small,
        ObjectSize::Large => SpriteSize::Large,
    }
}
