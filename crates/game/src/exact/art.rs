use data::assets::art::{AffineTileIndex, Cell, TILE_SIDE, Tile, TileSheet};

#[must_use]
pub const fn cell_word(cell: Cell) -> u16 {
    cell.tilemap_word()
}

pub(crate) const TILE_WORDS: usize = 2 * TILE_SIDE;

#[must_use]
pub fn planar_2bpp(tiles: &[Tile]) -> Option<Vec<u16>> {
    tiles
        .iter()
        .flat_map(|tile| &tile.0)
        .map(|row| {
            if row.iter().any(|&pixel| pixel > 3) {
                return None;
            }
            let [low, high, ..] = row_planes(*row);
            Some(u16::from_le_bytes([low, high]))
        })
        .collect()
}

#[must_use]
pub fn planar_4bpp(sheet: &TileSheet) -> Vec<u8> {
    planar_words(sheet).flat_map(u16::to_le_bytes).collect()
}

pub(crate) fn planar_words(sheet: &TileSheet) -> impl Iterator<Item = u16> {
    sheet.0.iter().flat_map(planar_tile)
}

pub(crate) fn planar_tile(tile: &Tile) -> [u16; TILE_WORDS] {
    let mut words = [0; TILE_WORDS];
    let (low, high) = words.split_at_mut(TILE_SIDE);
    for ((&row, low), high) in tile.0.iter().zip(low).zip(high) {
        let [zero, one, two, three] = row_planes(row);
        *low = u16::from_le_bytes([zero, one]);
        *high = u16::from_le_bytes([two, three]);
    }
    words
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

pub(crate) fn affine_map_patch(
    vram: &mut [u16],
    start: usize,
    tiles: impl ExactSizeIterator<Item = AffineTileIndex>,
) -> Option<()> {
    let words = vram.get_mut(start..start.checked_add(tiles.len())?)?;
    for (word, AffineTileIndex(tile)) in words.iter_mut().zip(tiles) {
        *word = (*word & 0xff00) | u16::from(tile);
    }
    Some(())
}
