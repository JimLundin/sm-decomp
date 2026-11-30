//! The shapes pictures are made of (docs/architecture/assets.md §2): indexed 8x8 tiles in a
//! sheet, colours in palettes, and cells that place a tile with a palette row and its flips.
//!
//! They hold pixels, colours and choices, not the hardware's encodings of them: the planar
//! tile bytes, the colour words in colour RAM and the tilemap word are `game::exact`'s.

use serde::{Deserialize, Serialize};

/// A tile's side in pixels.
pub const TILE_SIDE: usize = 8;

pub use types::{Colour, ROW_COLOURS, RowColours};

/// A row with every colour set to black.
pub const BLACK_ROW: RowColours = RowColours([Colour::BLACK; ROW_COLOURS]);

/// Palette rows in order, with the unused high bit of each imported word retained for exact
/// output and existing encoded content. Gameplay reads the checked RGB colours.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(from = "Vec<ColourWords>", into = "Vec<ColourWords>")]
pub struct PaletteSet(Vec<(RowColours, u16)>);

type ColourWords = [u16; ROW_COLOURS];
const HIGH_BIT: u16 = 0x8000;

impl PaletteSet {
    /// The RGB colours of each row.
    pub fn rows(&self) -> impl ExactSizeIterator<Item = &RowColours> {
        self.0.iter().map(|(row, _)| row)
    }

    /// The original words in each row, including the unused high bits.
    pub fn words(&self) -> impl Iterator<Item = ColourWords> {
        self.0.iter().map(|(row, high_bits)| {
            let mut words = row.0.map(Colour::bits);
            for (slot, word) in words.iter_mut().enumerate() {
                if high_bits & (1 << slot) != 0 {
                    *word |= HIGH_BIT;
                }
            }
            words
        })
    }
}

impl From<Vec<RowColours>> for PaletteSet {
    fn from(rows: Vec<RowColours>) -> Self {
        Self(rows.into_iter().map(|row| (row, 0)).collect())
    }
}

impl From<Vec<ColourWords>> for PaletteSet {
    fn from(words: Vec<ColourWords>) -> Self {
        Self(
            words
                .into_iter()
                .map(|row| {
                    let mut high_bits = 0;
                    for (slot, word) in row.iter().enumerate() {
                        if word & HIGH_BIT != 0 {
                            high_bits |= 1 << slot;
                        }
                    }
                    let colours =
                        row.map(|word| Colour::from_channels([word, word >> 5, word >> 10]));
                    (RowColours(colours), high_bits)
                })
                .collect(),
        )
    }
}

impl From<PaletteSet> for Vec<ColourWords> {
    fn from(palettes: PaletteSet) -> Self {
        palettes.words().collect()
    }
}

/// An 8x8 tile of indexed pixels, row by row from the top, each a colour's place in a palette
/// row: 0 to 15 in a 4bpp sheet.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Tile(pub [[u8; TILE_SIDE]; TILE_SIDE]);

/// Tiles in order, as an indexed image cut into 8x8 tiles; a [`TileRef`] counts from the first.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct TileSheet(pub Vec<Tile>);

/// A tile's place among the tiles a background draws from: ten bits.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct TileRef(pub u16);

/// Which of a background's eight palette rows a cell draws with.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct PaletteRow(pub u8);

/// A tile placed in a layer: which tile, in which palette row, whether it draws above the
/// layer's low-priority cells, and its mirrorings.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Cell {
    /// The tile.
    pub tile: TileRef,
    /// Its palette row.
    pub palette: PaletteRow,
    /// Whether it draws above the layer's low-priority cells.
    pub priority: bool,
    /// Mirrored left to right.
    pub flip_x: bool,
    /// Mirrored top to bottom.
    pub flip_y: bool,
}

impl Cell {
    /// The shared model-facing picture and flips.
    #[must_use]
    pub fn look(self) -> Option<types::Look> {
        let flip = match (self.flip_x, self.flip_y) {
            (false, false) => types::Flip::None,
            (true, false) => types::Flip::Across,
            (false, true) => types::Flip::Down,
            (true, true) => types::Flip::Both,
        };
        Some(types::Look {
            picture: types::Picture::new(self.tile.0)?,
            flip,
        })
    }
}

/// A 16x16 block's picture: four cells, as Tiled builds a 16x16 tile of 8x8s.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct BlockLook {
    /// The top-left cell.
    pub top_left: Cell,
    /// The top-right cell.
    pub top_right: Cell,
    /// The bottom-left cell.
    pub bottom_left: Cell,
    /// The bottom-right cell.
    pub bottom_right: Cell,
}

impl BlockLook {
    /// The four cells in reading order: top left, top right, bottom left, bottom right.
    #[must_use]
    pub const fn cells(self) -> [Cell; 4] {
        [
            self.top_left,
            self.top_right,
            self.bottom_left,
            self.bottom_right,
        ]
    }

    /// The look of four cells in reading order.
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
