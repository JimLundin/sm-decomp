//! Sprites and spritemaps in draw order, with offsets relative to the map's origin.

use types::Pair;

/// A sprite's size: which of the two sizes the object select register names.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SpriteSize {
    /// The small size.
    #[default]
    Small,
    /// The large size.
    Large,
}

/// A sprite's tile and attributes, the second word of an OAM entry.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct SpriteAttributes {
    /// The tile, nine bits: the name table's bit and the tile number.
    pub tile: u16,
    /// The palette, 0 to 7.
    pub palette: u8,
    /// The priority relative to the backgrounds, 0 to 3.
    pub priority: u8,
    /// Mirrored left to right.
    pub flip_x: bool,
    /// Mirrored top to bottom.
    pub flip_y: bool,
}

impl SpriteAttributes {
    /// The attributes of an OAM word, `YXppPPPt tttttttt`.
    #[must_use]
    pub const fn from_word(word: u16) -> Self {
        let [_, high] = word.to_le_bytes();
        Self {
            tile: word & 0x01FF,
            palette: (high >> 1) & 7,
            priority: (high >> 4) & 3,
            flip_x: high & 0x40 != 0,
            flip_y: high & 0x80 != 0,
        }
    }

    /// The OAM word, as the original stores it.
    #[must_use]
    pub fn word(self) -> u16 {
        let high = ((self.palette & 7) << 1)
            | ((self.priority & 3) << 4)
            | (u8::from(self.flip_x) << 6)
            | (u8::from(self.flip_y) << 7);
        (u16::from(high) << 8) | (self.tile & 0x01FF)
    }
}

/// One sprite of a spritemap, placed relative to the spritemap's origin.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct SpritemapEntry {
    /// The X offset, nine bits sign-extended. The original adds the whole first word to the
    /// origin and keeps the sum's low nine bits, so bits 9 to 14 (set in some of Samus's
    /// entries) never reach OAM and aren't kept.
    pub x: i16,
    /// The Y offset. Only the sum's low byte reaches OAM, so its sign doesn't matter.
    pub y: u8,
    /// The sprite's size.
    pub size: SpriteSize,
    /// The tile and attributes, copied to OAM as they are.
    pub attributes: SpriteAttributes,
}

/// A spritemap: its sprites in the order they are written to OAM.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Spritemap {
    /// The sprites, first written first.
    pub entries: Vec<SpritemapEntry>,
}

/// One extended-map sprite. The entire X word participates in the encoder's
/// horizontal addition, whose carry also affects the Y coordinate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExtendedPiece {
    /// The interpreted sprite map entry.
    pub sprite: SpritemapEntry,
    /// The X offset word, including the size flag.
    pub x_word: u16,
}

/// A map placed at an offset from the actor's origin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExtendedMap {
    /// The submap's origin relative to the actor.
    pub offset: Pair<i16>,
    /// In native draw order.
    pub pieces: Vec<ExtendedPiece>,
}

#[cfg(test)]
mod tests;
