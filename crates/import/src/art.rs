use data::assets::art::{Cell, Colour, TILE_SIDE, Tile, TileSheet};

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
            Self::Two => 16,
            Self::Four => 32,
            Self::Eight => 64,
        }
    }
}

pub(crate) fn sheet(bytes: &[u8], depth: Depth) -> Option<TileSheet> {
    let tiles = bytes.chunks_exact(depth.tile_bytes());
    if !tiles.remainder().is_empty() {
        return None;
    }
    let tile = match depth {
        Depth::Two | Depth::Four => planes,
        Depth::Eight => pixels,
    };
    Some(TileSheet(tiles.map(tile).collect()))
}

fn planes(bytes: &[u8]) -> Tile {
    let mut tile = Tile::default();
    for (pair, planes) in bytes.as_chunks::<16>().0.iter().enumerate() {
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

fn pixels(bytes: &[u8]) -> Tile {
    let mut tile = Tile::default();
    for (row, pixels) in tile.0.iter_mut().zip(bytes.as_chunks::<TILE_SIDE>().0) {
        *row = *pixels;
    }
    tile
}

#[cfg(test)]
mod tests;
