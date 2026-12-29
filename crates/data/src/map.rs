use crate::room::Area;
use enum_map::EnumMap;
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
pub const PAGE_COLUMNS: u8 = MAP_COLUMNS / 2;
pub const MAP_ROWS: u8 = 32;
pub const MAP_BIT_BYTES: usize = 0x100;
pub const MAP_PICTURE_COLUMNS: u8 = 66;
const PAGE_BYTES: usize = MAP_BIT_BYTES / 2;
const ROW_BYTES: usize = core::mem::size_of::<u64>() / 2;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MapCells(pub [u64; 32]);

struct BitmapSlot {
    row: usize,
    column: usize,
}

const fn bitmap_slot(byte: usize) -> BitmapSlot {
    let row = byte % PAGE_BYTES / ROW_BYTES;
    let column = (byte / PAGE_BYTES)
        .strict_mul(ROW_BYTES)
        .strict_add(byte % ROW_BYTES);
    BitmapSlot { row, column }
}

const fn bitmap_byte(BitmapSlot { row, column }: BitmapSlot) -> usize {
    (column / ROW_BYTES)
        .strict_mul(PAGE_BYTES)
        .strict_add(row.strict_mul(ROW_BYTES))
        .strict_add(column % ROW_BYTES)
}

fn bitmap_row(bitmap: &[u8; MAP_BIT_BYTES], row: usize) -> [u8; 8] {
    core::array::from_fn(|column| {
        bitmap
            .get(bitmap_byte(BitmapSlot { row, column }))
            .copied()
            .unwrap_or(0)
            .reverse_bits()
    })
}

fn bitmap_rows(bitmap: &[u8; MAP_BIT_BYTES]) -> [[u8; 8]; 32] {
    core::array::from_fn(|row| bitmap_row(bitmap, row))
}

impl MapCells {
    #[must_use]
    pub fn from_bitmap(bitmap: &[u8; MAP_BIT_BYTES]) -> Self {
        Self(bitmap_rows(bitmap).map(u64::from_le_bytes))
    }

    #[must_use]
    pub fn to_bitmap(&self) -> [u8; MAP_BIT_BYTES] {
        core::array::from_fn(|index| {
            let BitmapSlot { row, column } = bitmap_slot(index);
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
            None
        } else {
            self.pictures
                .get(y.strict_mul(columns).strict_add(x))
                .copied()
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(try_from = "Vec<AreaMap>")]
pub struct AreaMaps {
    by_area: EnumMap<types::Area, AreaMap>,
    order: Vec<types::Area>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AreaMapFault {
    Unmapped(Area),
    Duplicate(Area),
    Missing(Area),
    PictureCount(Area),
}

impl core::fmt::Display for AreaMapFault {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Unmapped(area) => write!(f, "area {area:?} has no map"),
            Self::Duplicate(area) => write!(f, "duplicate map for {area:?}"),
            Self::Missing(area) => write!(f, "missing map for {area:?}"),
            Self::PictureCount(area) => write!(f, "wrong map picture count for {area:?}"),
        }
    }
}

fn insert_map(
    by_area: &mut EnumMap<types::Area, Option<AreaMap>>,
    map: AreaMap,
    size: usize,
) -> Result<types::Area, AreaMapFault> {
    let area = types::Area::try_from(map.area).map_err(AreaMapFault::Unmapped)?;
    let slot = &mut by_area[area];
    match slot {
        Some(_) => Err(AreaMapFault::Duplicate(map.area)),
        None => {
            check_picture_count(&map, size)?;
            let _ = slot.insert(map);
            Ok(area)
        }
    }
}

const fn check_picture_count(map: &AreaMap, size: usize) -> Result<(), AreaMapFault> {
    if map.pictures.len() == size {
        Ok(())
    } else {
        Err(AreaMapFault::PictureCount(map.area))
    }
}

impl TryFrom<Vec<AreaMap>> for AreaMaps {
    type Error = AreaMapFault;

    fn try_from(maps: Vec<AreaMap>) -> Result<Self, Self::Error> {
        let size = usize::from(MAP_PICTURE_COLUMNS).wrapping_mul(usize::from(MAP_ROWS));
        let mut by_area = EnumMap::<types::Area, Option<AreaMap>>::default();
        let order = maps
            .into_iter()
            .map(|map| insert_map(&mut by_area, map, size))
            .collect::<Result<Vec<types::Area>, AreaMapFault>>()?;
        let grouped = by_area.try_map(present_map)?;
        Ok(Self {
            by_area: grouped,
            order,
        })
    }
}

impl Serialize for AreaMaps {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(self.order.iter().map(|&area| self.get(area)))
    }
}

impl AreaMaps {
    #[must_use]
    pub fn get(&self, area: types::Area) -> &AreaMap {
        &self.by_area[area]
    }
}

#[cfg(test)]
mod tests;

fn present_map(area: types::Area, map: Option<AreaMap>) -> Result<AreaMap, AreaMapFault> {
    map.ok_or_else(|| AreaMapFault::Missing(Area::from(area)))
}
