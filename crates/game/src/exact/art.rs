use data::assets::art::{BackgroundPriority, Cell, TILE_SIDE, Tile, TileSheet};
#[cfg(test)]
use data::level::AxisFlip;

#[cfg(test)]
use data::assets::art::{PaletteRow, TileRef};

const TILE_BITS: u16 = 0x03FF;
const PALETTE_SHIFT: u16 = 10;
const PALETTE_BITS: u16 = 0x07;
const PRIORITY_BIT: u16 = 0x2000;
const FLIP_X_BIT: u16 = 0x4000;
const FLIP_Y_BIT: u16 = 0x8000;

#[must_use]
pub const fn cell_word(cell: Cell) -> u16 {
    let palette = u16::from_le_bytes([cell.palette.0, 0]) & PALETTE_BITS;
    (cell.tile.0 & TILE_BITS)
        | (palette << PALETTE_SHIFT)
        | if matches!(cell.priority, BackgroundPriority::Front) {
            PRIORITY_BIT
        } else {
            0
        }
        | if cell.flip_x.reversed() {
            FLIP_X_BIT
        } else {
            0
        }
        | if cell.flip_y.reversed() {
            FLIP_Y_BIT
        } else {
            0
        }
}

#[cfg(test)]
#[must_use]
pub(super) const fn test_cell(word: u16) -> Cell {
    let [palette, _] = ((word >> PALETTE_SHIFT) & PALETTE_BITS).to_le_bytes();
    Cell {
        tile: TileRef(word & TILE_BITS),
        palette: PaletteRow(palette),
        priority: BackgroundPriority::from_mask(word & PRIORITY_BIT),
        flip_x: AxisFlip::from_mask(word & FLIP_X_BIT),
        flip_y: AxisFlip::from_mask(word & FLIP_Y_BIT),
    }
}

const TILE_BYTES: usize = 32;

#[must_use]
pub fn planar_4bpp(sheet: &TileSheet) -> Vec<u8> {
    sheet.0.iter().flat_map(planar_tile).collect()
}

fn planar_tile(tile: &Tile) -> [u8; TILE_BYTES] {
    let mut bytes = [0; TILE_BYTES];
    let (planes, _) = bytes.as_chunks_mut::<16>();
    let [low, high] = planes else {
        return bytes;
    };
    for ((row, low), high) in tile
        .0
        .iter()
        .zip(low.as_chunks_mut::<2>().0)
        .zip(high.as_chunks_mut::<2>().0)
    {
        let [zero, one, two, three] = row_planes(*row);
        *low = [zero, one];
        *high = [two, three];
    }
    bytes
}

fn row_planes(row: [u8; TILE_SIDE]) -> [u8; 4] {
    let mut planes = [0u8; 4];
    for (x, pixel) in row.into_iter().enumerate() {
        let shift = TILE_SIDE.wrapping_sub(1).wrapping_sub(x);
        let [zero, one, two, three] = &mut planes;
        *zero |= (pixel & 1) << shift;
        *one |= ((pixel >> 1) & 1) << shift;
        *two |= ((pixel >> 2) & 1) << shift;
        *three |= ((pixel >> 3) & 1) << shift;
    }
    planes
}
