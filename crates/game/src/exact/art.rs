use data::assets::art::{Cell, TILE_SIDE, Tile, TileSheet};

#[must_use]
pub const fn cell_word(cell: Cell) -> u16 {
    cell.tilemap_word()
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
