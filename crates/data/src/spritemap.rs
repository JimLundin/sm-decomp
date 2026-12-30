use render::piece::PieceOffset;
pub use render::sprite::SpriteFigure;
use render::sprite::{self, SpriteColourRow, SpritePicture, SpritePriority};
use types::Flip;

#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Deserialize)]
pub enum SpriteSize {
    Small,
    Large,
}

#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Deserialize)]
pub struct SpriteAttributes {
    pub tile: u16,
    pub palette: u8,
    pub priority: u8,
    pub flip: Flip,
}

impl Default for SpriteAttributes {
    fn default() -> Self {
        Self {
            tile: 0,
            palette: 0,
            priority: 0,
            flip: Flip::None,
        }
    }
}

impl SpriteAttributes {
    #[must_use]
    pub const fn from_word(word: u16) -> Self {
        let [_, high] = word.to_le_bytes();
        Self {
            tile: word & 0x01FF,
            palette: (high >> 1) & 7,
            priority: (high >> 4) & 3,
            flip: match high >> 6 {
                0 => Flip::None,
                1 => Flip::Across,
                2 => Flip::Down,
                _ => Flip::Both,
            },
        }
    }

    #[must_use]
    pub fn word(self) -> u16 {
        let flip_bits = match self.flip {
            Flip::None => 0,
            Flip::Across => 0x40,
            Flip::Down => 0x80,
            Flip::Both => 0xC0,
        };
        let high = ((self.palette & 7) << 1) | ((self.priority & 3) << 4) | flip_bits;
        (u16::from(high) << 8) | (self.tile & 0x01FF)
    }
}

#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Deserialize)]
pub struct SpritemapEntry {
    pub x: i16,
    pub y: u8,
    pub size: SpriteSize,
    pub attributes: SpriteAttributes,
}

impl Default for SpritemapEntry {
    fn default() -> Self {
        Self {
            x: 0,
            y: 0,
            size: SpriteSize::Small,
            attributes: SpriteAttributes::default(),
        }
    }
}

#[derive(serde::Serialize, Clone, Debug, Default, PartialEq, Eq, Hash, serde::Deserialize)]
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
            look: sprite::SpriteLook {
                size: match self.size {
                    SpriteSize::Small => sprite::SpriteSize::Small,
                    SpriteSize::Large => sprite::SpriteSize::Large,
                },
                picture: SpritePicture::new(tile)?,
                colour_row: SpriteColourRow::new(palette)?,
                priority: SpritePriority::new(priority)?,
                flip,
            },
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
        SpriteFigure::new(self.pieces()?, Vec::new())
    }

    #[must_use]
    pub fn pieces(&self) -> Option<Vec<sprite::SpritePiece>> {
        Option::from_iter(self.entries.iter().map(|entry| entry.piece()))
    }
    #[must_use]
    pub fn wrapping_figure(&self) -> Option<SpriteFigure> {
        let pieces = self.entries.iter().map(|entry| entry.wrapping_piece());
        SpriteFigure::new(Option::from_iter(pieces)?, Vec::new())
    }
}

#[cfg(test)]
mod tests;
