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
    pub priority: bool,
    pub flip_x: bool,
    pub flip_y: bool,
}

impl Cell {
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
