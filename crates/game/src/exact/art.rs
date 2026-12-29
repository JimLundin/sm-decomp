use data::assets::art::{AffineTileIndex, Cell, TILE_SIDE, Tile, TileSheet};

#[must_use]
pub const fn cell_word(cell: Cell) -> u16 {
    cell.tilemap_word()
}

pub(crate) const TILE_WORDS: usize = 2 * TILE_SIDE;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VideoFault {
    OutsideVram,
    ArtRejected,
    ArtMissing,
    DisplayUnsupported,
    OutOfOrder,
}

#[must_use]
pub fn planar_2bpp(tiles: &[Tile]) -> Option<Vec<u16>> {
    tiles
        .iter()
        .flat_map(|Tile(rows)| rows.iter().copied())
        .map(two_plane_row)
        .collect()
}

#[must_use]
pub fn planar_4bpp(sheet: &TileSheet) -> Vec<u8> {
    planar_words(sheet)
        .into_iter()
        .flat_map(u16::to_le_bytes)
        .collect()
}

pub(crate) fn planar_words(sheet: &TileSheet) -> Vec<u16> {
    sheet.as_slice().iter().flat_map(planar_tile).collect()
}

pub(super) fn write_planar_sheet(
    sheet: &TileSheet,
    destination: &mut [u16],
) -> Result<(), VideoFault> {
    if sheet.as_slice().len().checked_mul(TILE_WORDS) == Some(destination.len()) {
        for (slot, word) in destination
            .iter_mut()
            .zip(sheet.as_slice().iter().flat_map(planar_tile))
        {
            *slot = word;
        }
        Ok(())
    } else {
        Err(VideoFault::ArtRejected)
    }
}

pub(crate) fn planar_tile(Tile(rows): &Tile) -> impl Iterator<Item = u16> {
    let planes = rows.map(row_planes);
    let low = planes.each_ref().map(|row| row.low);
    let high = planes.map(|row| row.high);
    low.into_iter().chain(high)
}

fn two_plane_row(row: [u8; TILE_SIDE]) -> Option<u16> {
    if row.iter().any(|&pixel| pixel > 3) {
        None
    } else {
        Some(row_planes(row).low)
    }
}

struct PlaneWords {
    low: u16,
    high: u16,
}

fn row_planes(row: [u8; TILE_SIDE]) -> PlaneWords {
    row.into_iter()
        .fold(PlaneBytes::EMPTY, PlaneBytes::with_pixel)
        .words()
}

struct PlaneBytes {
    zero: u8,
    one: u8,
    two: u8,
    three: u8,
}

impl PlaneBytes {
    const EMPTY: Self = Self {
        zero: 0,
        one: 0,
        two: 0,
        three: 0,
    };

    const fn with_pixel(self, pixel: u8) -> Self {
        Self {
            zero: (self.zero << 1) | (pixel & 1),
            one: (self.one << 1) | ((pixel >> 1) & 1),
            two: (self.two << 1) | ((pixel >> 2) & 1),
            three: (self.three << 1) | ((pixel >> 3) & 1),
        }
    }

    const fn words(self) -> PlaneWords {
        PlaneWords {
            low: u16::from_le_bytes([self.zero, self.one]),
            high: u16::from_le_bytes([self.two, self.three]),
        }
    }
}

pub(crate) fn affine_map_patch(
    vram: &mut [u16],
    start: usize,
    tiles: &[AffineTileIndex],
) -> Result<(), VideoFault> {
    let words = start
        .checked_add(tiles.len())
        .and_then(|end| vram.get_mut(start..end))
        .ok_or(VideoFault::OutsideVram)?;
    for (word, &AffineTileIndex(tile)) in words.iter_mut().zip(tiles) {
        *word = (*word & 0xff00) | u16::from(tile);
    }
    Ok(())
}
