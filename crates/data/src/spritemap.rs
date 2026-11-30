use types::Pair;

#[derive(
    serde::Serialize, serde::Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, Hash,
)]
pub enum SpriteSize {
    #[default]
    Small,
    Large,
}

#[derive(
    serde::Serialize, serde::Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, Hash,
)]
pub struct SpriteAttributes {
    pub tile: u16,
    pub palette: u8,
    pub priority: u8,
    pub flip_x: bool,
    pub flip_y: bool,
}

impl SpriteAttributes {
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

    #[must_use]
    pub fn word(self) -> u16 {
        let high = ((self.palette & 7) << 1)
            | ((self.priority & 3) << 4)
            | (u8::from(self.flip_x) << 6)
            | (u8::from(self.flip_y) << 7);
        (u16::from(high) << 8) | (self.tile & 0x01FF)
    }
}

#[derive(
    serde::Serialize, serde::Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, Hash,
)]
pub struct SpritemapEntry {
    pub x: i16,
    pub y: u8,
    pub size: SpriteSize,
    pub attributes: SpriteAttributes,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Spritemap {
    pub entries: Vec<SpritemapEntry>,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExtendedPiece {
    pub sprite: SpritemapEntry,
    pub x_word: u16,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct ExtendedMap {
    pub offset: Pair<i16>,
    pub pieces: Vec<ExtendedPiece>,
}

#[cfg(test)]
mod tests;
