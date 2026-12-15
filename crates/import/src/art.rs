use data::assets::art::{
    BackgroundPriority, Cell, Colour, PaletteRow, TILE_SIDE, Tile, TileRef, TileSheet,
};
use data::level::AxisFlip;

const TILE_BITS: u16 = 0x03FF;
const PALETTE_SHIFT: u16 = 10;
const PALETTE_BITS: u16 = 0x07;
const PRIORITY_BIT: u16 = 0x2000;
const FLIP_X_BIT: u16 = 0x4000;
const FLIP_Y_BIT: u16 = 0x8000;

pub const fn cell(word: u16) -> Cell {
    let [palette, _] = ((word >> PALETTE_SHIFT) & PALETTE_BITS).to_le_bytes();
    Cell {
        tile: TileRef(word & TILE_BITS),
        palette: PaletteRow(palette),
        priority: BackgroundPriority::from_mask(word & PRIORITY_BIT),
        flip_x: AxisFlip::from_mask(word & FLIP_X_BIT),
        flip_y: AxisFlip::from_mask(word & FLIP_Y_BIT),
    }
}

pub fn words<const N: usize>(bytes: &[u8]) -> Option<[u16; N]> {
    let (words, remaining) = bytes.as_chunks::<2>();
    if !remaining.is_empty() {
        return None;
    }
    let words: &[[u8; 2]; N] = words.try_into().ok()?;
    Some(words.map(u16::from_le_bytes))
}

pub fn colours<const N: usize>(bytes: &[u8]) -> Option<[Colour; N]> {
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
