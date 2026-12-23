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
        .flat_map(|Tile(rows)| rows)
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
    sheet.as_slice().iter().flat_map(planar_tile)
}

pub(crate) fn planar_tile(Tile(rows): &Tile) -> impl Iterator<Item = u16> {
    let planes = rows.map(row_planes);
    let low = planes.map(|[a, b, ..]| u16::from_le_bytes([a, b]));
    let high = planes.map(|[_, _, c, d]| u16::from_le_bytes([c, d]));
    low.into_iter().chain(high)
}

fn row_planes(row: [u8; TILE_SIDE]) -> [u8; 4] {
    row.into_iter()
        .enumerate()
        .fold([0; 4], |planes, (x, pixel)| add_pixel(planes, x, pixel))
}

const fn add_pixel([zero, one, two, three]: [u8; 4], x: usize, pixel: u8) -> [u8; 4] {
    let shift = TILE_SIDE.wrapping_sub(1).wrapping_sub(x);
    [
        zero | ((pixel & 1) << shift),
        one | (((pixel >> 1) & 1) << shift),
        two | (((pixel >> 2) & 1) << shift),
        three | (((pixel >> 3) & 1) << shift),
    ]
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
