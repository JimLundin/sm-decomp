use crate::reader::{complete_records, word_rows};
use data::assets::art::{Cell, Colour, TILE_SIDE, Tile, TileSheet};

const PLANE_PAIR_BYTES: usize = TILE_SIDE * 2;

pub(crate) const fn cell(word: u16) -> Cell {
    Cell::from_tilemap_word(word)
}

pub(crate) fn words<const N: usize>(bytes: &[u8]) -> Option<[u16; N]> {
    let array: &[[u8; 2]; N] = complete_records::<u8, 2>(bytes)?.try_into().ok()?;
    Some(array.map(u16::from_le_bytes))
}

pub(crate) fn colours<const N: usize>(bytes: &[u8]) -> Option<[Colour; N]> {
    let mut colours = std::array::repeat(Colour::BLACK);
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
            let rows = complete_records::<u8, TILE_SIDE>(bytes)?;
            let tiles = complete_records(rows)?;
            tiles.iter().copied().map(Tile).collect()
        }
    };
    Some(TileSheet(tiles))
}

fn planar_tiles<const PAIRS: usize>(bytes: &[u8]) -> Option<Vec<Tile>> {
    let planes = word_rows::<TILE_SIDE>(bytes)?;
    let tiles = complete_records::<[[u8; 2]; TILE_SIDE], PAIRS>(planes)?;
    Some(tiles.iter().map(|tile| planar_tile(tile)).collect())
}

fn planar_tile(planes: &[[[u8; 2]; TILE_SIDE]]) -> Tile {
    let Tile(mut pixels) = Tile::default();
    for (pair, plane) in planes.iter().enumerate() {
        for (row, &bits) in pixels.iter_mut().zip(plane) {
            add_planes(row, bits, pair.strict_mul(2));
        }
    }
    Tile(pixels)
}

fn add_planes(row: &mut [u8; TILE_SIDE], [low, high]: [u8; 2], position: usize) {
    for (x, pixel) in row.iter_mut().enumerate() {
        let shift = TILE_SIDE.strict_sub(1).strict_sub(x);
        let index = ((low >> shift) & 1) | (((high >> shift) & 1) << 1);
        *pixel |= index << position;
    }
}

#[cfg(test)]
mod tests;
