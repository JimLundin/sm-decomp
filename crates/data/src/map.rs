use crate::room::Area;
use serde::{Deserialize, Serialize};

pub const MAPPED_AREAS: [Area; 7] = [
    Area::Crateria,
    Area::Brinstar,
    Area::Norfair,
    Area::WreckedShip,
    Area::Maridia,
    Area::Tourian,
    Area::Ceres,
];
pub const MAP_COLUMNS: u8 = 64;
pub const PAGE_COLUMNS: u8 = 32;
pub const MAP_ROWS: u8 = 32;
pub const MAP_BIT_BYTES: usize = 0x100;
pub const MAP_TILEMAP_WORDS: usize = 0x800;
pub const BEYOND_WORDS: usize = 0x400;
const PAGE_BYTES: usize = 0x80;
const ROW_BYTES: usize = 4;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MapCells(pub [u64; 32]);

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

const BITS: [u8; 8] = [0, 1, 2, 3, 4, 5, 6, 7];

impl MapCells {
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

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct AreaMap {
    pub area: Area,
    pub tiles: Vec<u16>,
    pub beyond: Vec<u16>,
    pub station: MapCells,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct AreaMaps(pub Vec<AreaMap>);

#[cfg(test)]
mod tests;
