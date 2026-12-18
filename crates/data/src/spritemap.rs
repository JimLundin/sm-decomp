use render::piece::PieceOffset;
use render::sprite::{self, SpriteColourRow, SpriteFigure, SpritePicture, SpritePriority};
use types::{Flip, Pair};

#[derive(
    serde::Serialize, Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Deserialize,
)]
pub enum SpriteSize {
    #[default]
    Small,
    Large,
}

#[derive(
    serde::Serialize, Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Deserialize,
)]
pub struct SpriteAttributes {
    pub tile: u16,
    pub palette: u8,
    pub priority: u8,
    pub flip: Flip,
}

impl SpriteAttributes {
    #[must_use]
    pub const fn from_word(word: u16) -> Self {
        let [_, high] = word.to_le_bytes();
        Self {
            tile: word & 0x01FF,
            palette: (high >> 1) & 7,
            priority: (high >> 4) & 3,
            flip: Flip::from_axes(Pair {
                x: high & 0x40 != 0,
                y: high & 0x80 != 0,
            }),
        }
    }

    #[must_use]
    pub fn word(self) -> u16 {
        let axes = self.flip.axes();
        let high = ((self.palette & 7) << 1)
            | ((self.priority & 3) << 4)
            | (u8::from(axes.x) << 6)
            | (u8::from(axes.y) << 7);
        (u16::from(high) << 8) | (self.tile & 0x01FF)
    }
}

#[derive(serde::Serialize, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct SpritemapEntry {
    pub x: i16,
    pub y: u8,
    pub size: SpriteSize,
    pub attributes: SpriteAttributes,
}

#[derive(serde::Serialize, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Spritemap {
    pub entries: Vec<SpritemapEntry>,
}

impl SpritemapEntry {
    #[must_use]
    pub fn piece(self) -> Option<sprite::SpritePiece> {
        let SpriteAttributes {
            tile,
            palette,
            priority,
            flip,
        } = self.attributes;
        Some(sprite::SpritePiece {
            offset: PieceOffset::new(self.x, self.y.cast_signed())?,
            size: match self.size {
                SpriteSize::Small => sprite::SpriteSize::Small,
                SpriteSize::Large => sprite::SpriteSize::Large,
            },
            picture: SpritePicture::new(tile)?,
            colour_row: SpriteColourRow::new(palette)?,
            priority: SpritePriority::new(priority)?,
            flip,
        })
    }
    #[must_use]
    pub fn wrapping_piece(self) -> Option<sprite::SpritePiece> {
        let x = wrapping_column(self.x);
        Self {
            x,
            attributes: SpriteAttributes::from_word(self.attributes.word()),
            ..self
        }
        .piece()
    }
}

#[must_use]
pub const fn wrapping_column(x: i16) -> i16 {
    const HALF_PLANE: i16 = 256;
    const PLANE: i16 = 512;
    x.wrapping_add(HALF_PLANE)
        .rem_euclid(PLANE)
        .strict_sub(HALF_PLANE)
}

impl Spritemap {
    #[must_use]
    pub fn figure(&self) -> Option<SpriteFigure> {
        let pieces = self.entries.iter().map(|entry| entry.piece());
        SpriteFigure::new(pieces.collect::<Option<_>>()?)
    }
    #[must_use]
    pub fn wrapping_figure(&self) -> Option<SpriteFigure> {
        let pieces = self.entries.iter().map(|entry| entry.wrapping_piece());
        SpriteFigure::new(pieces.collect::<Option<_>>()?)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct ExtendedPiece {
    pub sprite: SpritemapEntry,
    pub x_word: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct ExtendedMap {
    pub offset: Pair<i16>,
    pub pieces: Vec<ExtendedPiece>,
}

#[cfg(test)]
mod tests;
