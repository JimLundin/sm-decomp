//! Decode the ROM representations of shared art.

use data::assets::art::{Cell, Colour, PaletteRow, TILE_SIDE, Tile, TileRef, TileSheet};

/// A tilemap word's tile number bits.
const TILE_BITS: u16 = 0x03FF;
/// A tilemap word's palette field: its shift and width.
const PALETTE_SHIFT: u16 = 10;
const PALETTE_BITS: u16 = 0x07;
const PRIORITY_BIT: u16 = 0x2000;
const FLIP_X_BIT: u16 = 0x4000;
const FLIP_Y_BIT: u16 = 0x8000;

/// The cell a tilemap word places: ten bits of tile, three of palette row, then priority and
/// the two flips.
pub const fn cell(word: u16) -> Cell {
    let [palette, _] = ((word >> PALETTE_SHIFT) & PALETTE_BITS).to_le_bytes();
    Cell {
        tile: TileRef(word & TILE_BITS),
        palette: PaletteRow(palette),
        priority: word & PRIORITY_BIT != 0,
        flip_x: word & FLIP_X_BIT != 0,
        flip_y: word & FLIP_Y_BIT != 0,
    }
}

/// A fixed number of complete words in little-endian order.
pub fn words<const N: usize>(bytes: &[u8]) -> Option<[u16; N]> {
    let (words, remaining) = bytes.as_chunks::<2>();
    if !remaining.is_empty() {
        return None;
    }
    let words: &[[u8; 2]; N] = words.try_into().ok()?;
    Some(words.map(u16::from_le_bytes))
}

/// A fixed number of complete 15-bit colours.
pub fn colours<const N: usize>(bytes: &[u8]) -> Option<[Colour; N]> {
    let mut colours = [Colour::BLACK; N];
    for (word, colour) in words::<N>(bytes)?.into_iter().zip(&mut colours) {
        *colour = Colour::new(word)?;
    }
    Some(colours)
}

/// Source bit depth of one indexed pixel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Depth {
    /// Two bit planes for four colours.
    Two,
    /// Four bit planes for sixteen colours.
    Four,
    /// One byte per pixel for Mode 7.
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

/// Decode complete 8×8 tiles. Two and four bitplane tiles store a pair of planes at a time,
/// with low-plane and high-plane bytes alternating by row. Mode 7 stores consecutive pixels.
pub fn sheet(bytes: &[u8], depth: Depth) -> Option<TileSheet> {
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
        for (row, &[low, high]) in tile.0.iter_mut().zip(planes.as_chunks::<2>().0) {
            for (x, pixel) in row.iter_mut().enumerate() {
                let shift = TILE_SIDE.wrapping_sub(1).wrapping_sub(x);
                let index = ((low >> shift) & 1) | (((high >> shift) & 1) << 1);
                *pixel |= index << pair.wrapping_mul(2);
            }
        }
    }
    tile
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
