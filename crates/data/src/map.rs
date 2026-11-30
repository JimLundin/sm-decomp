//! The area maps: each area's map tilemap, the pictures past its last column and the cells its map
//! station reveals, and the bitmap layout the explored cells share with the station's.
//!
//! An area's map is 64 by 32 cells, two pages of 32 by 32 side by side. A bitmap of it keeps one
//! bit per cell, four bytes per row and 80h bytes per page, the most significant bit leftmost; the
//! map tilemap keeps one tilemap word per cell, 20h words per row and 400h words per page.

use crate::room::Area;
use serde::{Deserialize, Serialize};

/// The areas with a map: the debug area's pointers name no map.
pub const MAPPED_AREAS: [Area; 7] = [
    Area::Crateria,
    Area::Brinstar,
    Area::Norfair,
    Area::WreckedShip,
    Area::Maridia,
    Area::Tourian,
    Area::Ceres,
];
/// A map's columns: two pages of [`PAGE_COLUMNS`] side by side.
pub const MAP_COLUMNS: u8 = 64;
/// A page's columns.
pub const PAGE_COLUMNS: u8 = 32;
/// A map's rows, the top one padding that no room is on.
pub const MAP_ROWS: u8 = 32;
/// A map bitmap's bytes: a page's rows top to bottom, then the other page's, four bytes a row,
/// the leftmost cell the most significant bit.
pub const MAP_BIT_BYTES: usize = 0x100;
/// A map tilemap's words: a page's rows top to bottom, then the other page's, a word a cell.
pub const MAP_TILEMAP_WORDS: usize = 0x800;
/// The words read past an area's tilemap: the next tilemap's left page, whose first columns the
/// mini-map shows past the map's last column.
pub const BEYOND_WORDS: usize = 0x400;
/// A bitmap's bytes per page.
const PAGE_BYTES: usize = 0x80;
/// A bitmap's bytes per page row.
const ROW_BYTES: usize = 4;

/// A set of a map's cells: the cells explored, or the cells a map station reveals. Row `y`'s
/// word holds the cell in column `x` at bit `x`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MapCells(pub [u64; 32]);

/// The row and the bit in its word of the cell that bit `bit` (0 the most significant) of bitmap
/// byte `byte` holds.
fn bitmap_cell(byte: usize, bit: u8) -> (usize, u64) {
    let page = byte / PAGE_BYTES;
    let row = byte % PAGE_BYTES / ROW_BYTES;
    let column = page
        .wrapping_mul(usize::from(PAGE_COLUMNS))
        .wrapping_add((byte % ROW_BYTES).wrapping_mul(8))
        .wrapping_add(usize::from(bit));
    let cell = u32::try_from(column)
        .ok()
        .and_then(|column| 1_u64.checked_shl(column))
        .unwrap_or(0);
    (row, cell)
}

/// A bitmap byte's bits, the most significant first.
const BITS: [u8; 8] = [0, 1, 2, 3, 4, 5, 6, 7];

impl MapCells {
    /// The set a bitmap in the original's layout holds.
    #[must_use]
    pub fn from_bitmap(bitmap: &[u8; MAP_BIT_BYTES]) -> Self {
        let mut cells = Self::default();
        for (index, &byte) in bitmap.iter().enumerate() {
            for &bit in BITS
                .iter()
                .filter(|&&bit| byte.wrapping_shl(u32::from(bit)) & 0x80 != 0)
            {
                let (row, cell) = bitmap_cell(index, bit);
                if let Some(word) = cells.0.get_mut(row) {
                    *word |= cell;
                }
            }
        }
        cells
    }

    /// The set as a bitmap in the original's layout.
    #[must_use]
    pub fn to_bitmap(&self) -> [u8; MAP_BIT_BYTES] {
        core::array::from_fn(|index| {
            BITS.iter().fold(0, |byte, &bit| {
                let (row, cell) = bitmap_cell(index, bit);
                let set = self.0.get(row).is_some_and(|word| word & cell != 0);
                (byte << 1) | u8::from(set)
            })
        })
    }
}

/// One area's map.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AreaMap {
    /// The area.
    pub area: Area,
    /// The map tilemap's words, a page's rows then the other's, as the PPU reads them.
    pub tiles: Vec<u16>,
    /// The [`BEYOND_WORDS`] words after them, laid out as a page.
    pub beyond: Vec<u16>,
    /// The cells the area's map station reveals.
    pub station: MapCells,
}

/// Every area's map, from the ROM.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AreaMaps(pub Vec<AreaMap>);

#[cfg(test)]
mod tests;
