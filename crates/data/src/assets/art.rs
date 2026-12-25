use crate::level::AxisFlip;
use serde::{Deserialize, Serialize};

pub const TILE_SIDE: usize = 8;

pub use render::{Colour, ROW_COLOURS, RowColours};

pub const BLACK_ROW: RowColours = RowColours([Colour::BLACK; ROW_COLOURS]);

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(from = "Vec<ColourWords>", into = "Vec<ColourWords>")]
pub struct PaletteSet(Vec<PaletteRowBits>);

#[derive(Clone, Debug, PartialEq, Eq)]
struct PaletteRowBits {
    colours: RowColours,
    high_bits: u16,
}

type ColourWords = [u16; ROW_COLOURS];
const HIGH_BIT: u16 = 0x8000;

impl PaletteSet {
    pub fn rows(&self) -> impl ExactSizeIterator<Item = &RowColours> {
        self.0.iter().map(|row| &row.colours)
    }

    pub fn words(&self) -> impl Iterator<Item = ColourWords> {
        self.0.iter().map(palette_words)
    }
}

impl From<Vec<RowColours>> for PaletteSet {
    fn from(rows: Vec<RowColours>) -> Self {
        Self(
            rows.into_iter()
                .map(|colours| PaletteRowBits {
                    colours,
                    high_bits: 0,
                })
                .collect(),
        )
    }
}

impl From<Vec<ColourWords>> for PaletteSet {
    fn from(words: Vec<ColourWords>) -> Self {
        Self(words.into_iter().map(palette_row).collect())
    }
}

fn palette_words(row: &PaletteRowBits) -> ColourWords {
    let RowColours(colours) = row.colours;
    let mut words = colours.map(Colour::bits);
    for (slot, word) in words.iter_mut().enumerate() {
        *word |= ((row.high_bits >> slot) & 1) << HIGH_BIT.trailing_zeros();
    }
    words
}

fn palette_row(row: ColourWords) -> PaletteRowBits {
    let high_bits = row
        .iter()
        .enumerate()
        .map(|(slot, word)| ((word & HIGH_BIT) >> HIGH_BIT.trailing_zeros()) << slot)
        .fold(0, core::ops::BitOr::bitor);
    let colours = row.map(|word| Colour::from_channels([word, word >> 5, word >> 10]));
    PaletteRowBits {
        colours: RowColours(colours),
        high_bits,
    }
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

impl Tile {
    #[must_use]
    pub fn fits_4bpp(&self) -> bool {
        self.0.iter().flatten().all(|&pixel| pixel < 16)
    }
}

impl TileSheet {
    #[must_use]
    pub const fn as_slice(&self) -> &[Tile] {
        self.0.as_slice()
    }

    #[must_use]
    pub fn fits_4bpp(&self) -> bool {
        self.0.iter().all(Tile::fits_4bpp)
    }

    pub(crate) fn check_layout(
        &self,
        count: usize,
        format: TileFormat,
    ) -> Result<(), TileSheetFault> {
        let tiles = self.as_slice();
        if tiles.len() == count {
            format.check_pixels(tiles)
        } else {
            Err(TileSheetFault::Count)
        }
    }
}

#[derive(Debug)]
pub(crate) enum TileSheetFault {
    Count,
    Pixels,
}

pub(crate) enum TileFormat {
    Unrestricted,
    Indexed2,
    Indexed4,
}

impl TileFormat {
    fn check_pixels(self, tiles: &[Tile]) -> Result<(), TileSheetFault> {
        let bad = match self {
            Self::Unrestricted => None,
            Self::Indexed2 => tiles.iter().find(|tile| !tile.is_2bpp()),
            Self::Indexed4 => tiles.iter().find(|tile| !tile.fits_4bpp()),
        };
        match bad {
            Some(_) => Err(TileSheetFault::Pixels),
            None => Ok(()),
        }
    }
}

impl Tile {
    fn is_2bpp(&self) -> bool {
        self.0.iter().flatten().all(|&pixel| pixel < 4)
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct TileRef(pub u16);

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct AffineTileIndex(pub u8);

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

const TILE_BITS: u16 = 0x03FF;
const PALETTE_SHIFT: u16 = 10;
const PALETTE_BITS: u16 = 0x07;
const PRIORITY_BIT: u16 = 0x2000;
const FLIP_X_BIT: u16 = 0x4000;
const FLIP_Y_BIT: u16 = 0x8000;

impl Cell {
    #[must_use]
    pub const fn from_tilemap_word(word: u16) -> Self {
        let [palette, _] = ((word >> PALETTE_SHIFT) & PALETTE_BITS).to_le_bytes();
        Self {
            tile: TileRef(word & TILE_BITS),
            palette: PaletteRow(palette),
            priority: BackgroundPriority::from_mask(word & PRIORITY_BIT),
            flip_x: AxisFlip::from_mask(word & FLIP_X_BIT),
            flip_y: AxisFlip::from_mask(word & FLIP_Y_BIT),
        }
    }

    #[must_use]
    pub const fn tilemap_word(self) -> u16 {
        let PaletteRow(row) = self.palette;
        let TileRef(tile) = self.tile;
        let palette = u16::from_le_bytes([row, 0]) & PALETTE_BITS;
        let priority = match self.priority {
            BackgroundPriority::Behind => 0,
            BackgroundPriority::Front => PRIORITY_BIT,
        };
        let flip_x = self.flip_x.reversed();
        let flip_y = self.flip_y.reversed();
        (tile & TILE_BITS)
            | (palette << PALETTE_SHIFT)
            | priority
            | if flip_x { FLIP_X_BIT } else { 0 }
            | if flip_y { FLIP_Y_BIT } else { 0 }
    }

    #[must_use]
    pub const fn from_look(
        look: types::Look,
        palette: PaletteRow,
        priority: BackgroundPriority,
    ) -> Self {
        let flipped = crate::level::cell::flips(look.flip);
        Self {
            tile: TileRef(look.picture.index()),
            palette,
            priority,
            flip_x: flipped.x,
            flip_y: flipped.y,
        }
    }

    #[must_use]
    pub fn look(self) -> Option<types::Look> {
        let TileRef(tile) = self.tile;
        Some(types::Look {
            picture: types::Picture::new(tile)?,
            flip: crate::level::cell::flip(self.flip_x, self.flip_y),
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
