use crate::reader::{Reader, Refused};
use crate::rom::{Lorom, RomAddress};
use data::level::slope::{COLUMNS, SHAPES, SQUARE_SHAPES, Slopes, Square, Surface};

const SURFACES: RomAddress = RomAddress::new(0x94, 0x8B2B);
const FACTORS: RomAddress = RomAddress::new(0x94, 0x8586);
const SQUARES: RomAddress = RomAddress::new(0x94, 0x8E54);

const FACTOR_BYTES: usize = 4;
const SOLID: u8 = 0x80;
const HEIGHT: u8 = 0x1f;

pub fn load(rom: Lorom<'_>) -> Result<Slopes, Refused> {
    let read = Reader::new(rom, "square slope shapes");
    let squares = read.bytes(SQUARES, SQUARE_SHAPES.wrapping_mul(4))?;
    let surfaces = read
        .record("slope surfaces")
        .bytes(SURFACES, SHAPES.wrapping_mul(COLUMNS))?;
    let factors = read
        .record("slope speed factors")
        .bytes(FACTORS, SHAPES.wrapping_mul(FACTOR_BYTES))?;
    Ok(decode(squares, surfaces, factors))
}

#[must_use]
fn decode(squares: &[u8], surfaces: &[u8], factors: &[u8]) -> Slopes {
    let squares = squares
        .as_chunks::<4>()
        .0
        .iter()
        .map(|quadrants| Square {
            solid: quadrants.map(|byte| byte & SOLID != 0),
        })
        .collect();
    let factors = factors.as_chunks::<FACTOR_BYTES>().0;
    let surfaces = surfaces
        .as_chunks::<COLUMNS>()
        .0
        .iter()
        .zip(factors)
        .map(|(tops, &[_, _, low, high])| Surface {
            tops: tops.map(|byte| byte & HEIGHT),
            factor: u16::from_le_bytes([low, high]),
        })
        .collect();
    Slopes::from_shapes(squares, surfaces)
}

#[cfg(test)]
mod tests;
