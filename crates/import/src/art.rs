use data::assets::art::{Cell, Colour, TILE_SIDE, Tile, TileSheet};

const PLANE_PAIR_BYTES: usize = TILE_SIDE * 2;

pub(crate) const fn cell(word: u16) -> Cell {
    Cell::from_tilemap_word(word)
}

pub(crate) fn words<const N: usize>(bytes: &[u8]) -> Option<[u16; N]> {
    let (words, remaining) = bytes.as_chunks::<2>();
    if !remaining.is_empty() {
        return None;
    }
    let array: &[[u8; 2]; N] = words.try_into().ok()?;
    Some(array.map(u16::from_le_bytes))
}

pub(crate) fn colours<const N: usize>(bytes: &[u8]) -> Option<[Colour; N]> {
    let mut colours = [Colour::BLACK; N];
    for (word, colour) in words::<N>(bytes)?.into_iter().zip(&mut colours) {
        *colour = Colour::new(word)?;
    }
    Some(colours)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Depth {
    Two,
    Four,
    Eight,
}

impl Depth {
    pub(crate) const fn tile_bytes(self) -> usize {
        match self {
            Self::Two => PLANE_PAIR_BYTES,
            Self::Four => PLANE_PAIR_BYTES * 2,
            Self::Eight => TILE_SIDE * TILE_SIDE,
        }
    }
}

pub(crate) fn sheet(bytes: &[u8], depth: Depth) -> Option<TileSheet> {
    let tiles = match depth {
        Depth::Two => planar_tiles::<1>(bytes)?,
        Depth::Four => planar_tiles::<2>(bytes)?,
        Depth::Eight => {
            let (rows, []) = bytes.as_chunks::<TILE_SIDE>() else {
                return None;
            };
            let (tiles, []) = rows.as_chunks::<TILE_SIDE>() else {
                return None;
            };
            tiles.iter().copied().map(Tile).collect()
        }
    };
    Some(TileSheet(tiles))
}

fn planar_tiles<const PAIRS: usize>(bytes: &[u8]) -> Option<Vec<Tile>> {
    let (pairs, []) = bytes.as_chunks::<PLANE_PAIR_BYTES>() else {
        return None;
    };
    let (tiles, []) = pairs.as_chunks::<PAIRS>() else {
        return None;
    };
    Some(tiles.iter().map(|tile| planes(tile)).collect())
}

fn planes(pairs: &[[u8; PLANE_PAIR_BYTES]]) -> Tile {
    let mut tile = Tile::default();
    for (pair, planes) in pairs.iter().enumerate() {
        for (row, &bits) in tile.0.iter_mut().zip(planes.as_chunks::<2>().0) {
            add_planes(row, bits, pair.wrapping_mul(2));
        }
    }
    tile
}

fn add_planes(row: &mut [u8; TILE_SIDE], [low, high]: [u8; 2], position: usize) {
    for (x, pixel) in row.iter_mut().enumerate() {
        let shift = TILE_SIDE.wrapping_sub(1).wrapping_sub(x);
        let index = ((low >> shift) & 1) | (((high >> shift) & 1) << 1);
        *pixel |= index << position;
    }
}

#[cfg(test)]
mod tests;
