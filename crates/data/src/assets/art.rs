use crate::level::AxisFlip;
use serde::{Deserialize, Serialize};

pub const TILE_SIDE: usize = 8;

pub use render::{Colour, ROW_COLOURS, RowColours};

pub const BLACK_ROW: RowColours = RowColours([Colour::BLACK; ROW_COLOURS]);

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(from = "Vec<ColourWords>", into = "Vec<ColourWords>")]
pub struct PaletteSet(Vec<(RowColours, u16)>);

type ColourWords = [u16; ROW_COLOURS];
const HIGH_BIT: u16 = 0x8000;

impl PaletteSet {
    pub fn rows(&self) -> impl ExactSizeIterator<Item = &RowColours> {
        self.0.iter().map(|(row, _)| row)
    }

    pub fn words(&self) -> impl Iterator<Item = ColourWords> {
        self.0.iter().map(palette_words)
    }
}

impl From<Vec<RowColours>> for PaletteSet {
    fn from(rows: Vec<RowColours>) -> Self {
        Self(rows.into_iter().map(|row| (row, 0)).collect())
    }
}

impl From<Vec<ColourWords>> for PaletteSet {
    fn from(words: Vec<ColourWords>) -> Self {
        Self(words.into_iter().map(palette_row).collect())
    }
}

fn palette_words((row, high_bits): &(RowColours, u16)) -> ColourWords {
    let mut words = row.0.map(Colour::bits);
    for (slot, word) in words.iter_mut().enumerate() {
        *word |= ((high_bits >> slot) & 1) << HIGH_BIT.trailing_zeros();
    }
    words
}

fn palette_row(row: ColourWords) -> (RowColours, u16) {
    let mut high_bits = 0;
    for (slot, word) in row.iter().enumerate() {
        high_bits |= u16::from(word & HIGH_BIT != 0) << slot;
    }
    let colours = row.map(|word| Colour::from_channels([word, word >> 5, word >> 10]));
    (RowColours(colours), high_bits)
}

impl From<PaletteSet> for Vec<ColourWords> {
    fn from(palettes: PaletteSet) -> Self {
        palettes.words().collect()
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Tile(pub [[u8; TILE_SIDE]; TILE_SIDE]);

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct TileSheet(pub Vec<Tile>);

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct TileRef(pub u16);

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct PaletteRow(pub u8);

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Cell {
    pub tile: TileRef,
    pub palette: PaletteRow,
    pub priority: BackgroundPriority,
    pub flip_x: AxisFlip,
    pub flip_y: AxisFlip,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[serde(from = "bool", into = "bool")]
pub enum BackgroundPriority {
    #[default]
    Behind,
    Front,
}

impl BackgroundPriority {
    #[must_use]
    pub const fn from_mask(masked: u16) -> Self {
        if masked == 0 {
            Self::Behind
        } else {
            Self::Front
        }
    }
}

impl From<bool> for BackgroundPriority {
    fn from(front: bool) -> Self {
        if front { Self::Front } else { Self::Behind }
    }
}

impl From<BackgroundPriority> for bool {
    fn from(priority: BackgroundPriority) -> Self {
        priority == BackgroundPriority::Front
    }
}

impl Cell {
    #[must_use]
    pub const fn from_look(
        look: types::Look,
        palette: PaletteRow,
        priority: BackgroundPriority,
    ) -> Self {
        let (flip_x, flip_y) = crate::level::cell::flips(look.flip);
        Self {
            tile: TileRef(look.picture.index()),
            palette,
            priority,
            flip_x,
            flip_y,
        }
    }

    #[must_use]
    pub fn look(self) -> Option<types::Look> {
        Some(types::Look {
            picture: types::Picture::new(self.tile.0)?,
            flip: crate::level::cell::flip((self.flip_x, self.flip_y)),
        })
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct BlockLook {
    pub top_left: Cell,
    pub top_right: Cell,
    pub bottom_left: Cell,
    pub bottom_right: Cell,
}

impl BlockLook {
    #[must_use]
    pub const fn cells(self) -> [Cell; 4] {
        [
            self.top_left,
            self.top_right,
            self.bottom_left,
            self.bottom_right,
        ]
    }

    #[must_use]
    pub const fn from_cells([top_left, top_right, bottom_left, bottom_right]: [Cell; 4]) -> Self {
        Self {
            top_left,
            top_right,
            bottom_left,
            bottom_right,
        }
    }
}
