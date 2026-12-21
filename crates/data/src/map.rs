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
pub const MAP_PICTURE_COLUMNS: u8 = 66;
const PAGE_BYTES: usize = 0x80;
const ROW_BYTES: usize = 4;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MapCells(pub [u64; 32]);

const fn bitmap_slot(byte: usize) -> (usize, usize) {
    let row = byte % PAGE_BYTES / ROW_BYTES;
    let column = (byte / PAGE_BYTES)
        .wrapping_mul(ROW_BYTES)
        .wrapping_add(byte % ROW_BYTES);
    (row, column)
}

fn bitmap_rows(bitmap: &[u8; MAP_BIT_BYTES]) -> [[u8; 8]; 32] {
    let mut rows = [[0; 8]; 32];
    for (index, &byte) in bitmap.iter().enumerate() {
        let (row, column) = bitmap_slot(index);
        if let Some(slot) = rows.get_mut(row).and_then(|word| word.get_mut(column)) {
            *slot = byte.reverse_bits();
        }
    }
    rows
}

impl MapCells {
    #[must_use]
    pub fn from_bitmap(bitmap: &[u8; MAP_BIT_BYTES]) -> Self {
        Self(bitmap_rows(bitmap).map(u64::from_le_bytes))
    }

    #[must_use]
    pub fn to_bitmap(&self) -> [u8; MAP_BIT_BYTES] {
        core::array::from_fn(|index| {
            let (row, column) = bitmap_slot(index);
            self.0
                .get(row)
                .and_then(|word| word.to_le_bytes().get(column).copied())
                .unwrap_or(0)
                .reverse_bits()
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AreaMap {
    pub area: Area,
    pub pictures: Vec<types::Look>,
    pub station: MapCells,
}

impl AreaMap {
    #[must_use]
    pub fn picture(&self, x: usize, y: usize) -> Option<types::Look> {
        let columns = usize::from(MAP_PICTURE_COLUMNS);
        if x >= columns || y >= usize::from(MAP_ROWS) {
            return None;
        }
        self.pictures
            .get(y.wrapping_mul(columns).wrapping_add(x))
            .copied()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AreaMaps(pub Vec<AreaMap>);

#[cfg(test)]
mod tests;
