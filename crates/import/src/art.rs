//! Decode the ROM representations of shared art.

use crate::rom::{AddressError, Lorom, RomAddress};

use data::assets::art::{Cell, Colour, PaletteRow, ROW_COLOURS, RowColours, TileRef};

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

/// An imported colour table could not be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColourError {
    /// The table is outside the image.
    Address(AddressError),
    /// The table at this address contains a word wider than 15 bits.
    Bits(RomAddress),
}

impl From<AddressError> for ColourError {
    fn from(error: AddressError) -> Self {
        Self::Address(error)
    }
}

/// A fixed number of complete words in little-endian order.
pub fn words<const N: usize>(bytes: &[u8]) -> Option<[u16; N]> {
    let (words, remaining) = bytes.as_chunks::<2>();
    if !remaining.is_empty() || words.len() != N {
        return None;
    }
    let mut out = [0; N];
    for (&word, out) in words.iter().zip(&mut out) {
        *out = u16::from_le_bytes(word);
    }
    Some(out)
}

/// A fixed number of complete 15-bit colours.
pub fn colours<const N: usize>(bytes: &[u8]) -> Option<[Colour; N]> {
    let mut colours = [Colour::BLACK; N];
    for (word, colour) in words::<N>(bytes)?.into_iter().zip(&mut colours) {
        *colour = Colour::new(word)?;
    }
    Some(colours)
}

/// A contiguous colour table at `at`.
pub fn read_colours<const N: usize>(
    rom: Lorom<'_>,
    at: RomAddress,
) -> Result<[Colour; N], ColourError> {
    colours(rom.read(at, N.saturating_mul(2))?).ok_or(ColourError::Bits(at))
}

/// One imported row.
pub fn palette(rom: Lorom<'_>, at: RomAddress) -> Result<RowColours, ColourError> {
    read_colours::<ROW_COLOURS>(rom, at).map(RowColours)
}

#[cfg(test)]
mod tests;
