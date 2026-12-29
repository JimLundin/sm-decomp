use crate::reader::{Reader, Refused};
use crate::rom::{Lorom, RomAddress};
use data::level::slope::{COLUMNS, Shape, Slopes, Square, Surface};
use types::Quarter;

const SHAPES: usize = 32;
const SQUARE_SHAPES: usize = 5;

const SURFACES: RomAddress = RomAddress::new(0x94, 0x8B2B);
const FACTORS: RomAddress = RomAddress::new(0x94, 0x8586);
const SQUARES: RomAddress = RomAddress::new(0x94, 0x8E54);

const FACTOR_BYTES: usize = 4;
const SOLID: u8 = 0x80;
const HEIGHT: u8 = 0x1f;

pub fn load(rom: Lorom<'_>) -> Result<Slopes, Refused> {
    let read = Reader::new(rom, "square slope shapes");
    let squares = read.records::<4>(SQUARES, SQUARE_SHAPES)?;
    let surfaces = read
        .record("slope surfaces")
        .records::<COLUMNS>(SURFACES, SHAPES)?;
    let factors = read
        .record("slope speed factors")
        .records::<FACTOR_BYTES>(FACTORS, SHAPES)?;
    Ok(decode(squares, surfaces, factors))
}

#[must_use]
fn decode(
    squares: &[[u8; 4]],
    surfaces: &[[u8; COLUMNS]],
    factors: &[[u8; FACTOR_BYTES]],
) -> Slopes {
    let decoded_squares = squares.iter().copied().map(square_shape);
    let decoded_surfaces = surfaces
        .iter()
        .zip(factors)
        .skip(SQUARE_SHAPES)
        .map(|(tops, &factor)| surface_shape(tops, factor));
    Slopes::from_shapes(decoded_squares.chain(decoded_surfaces).collect())
}

fn square_shape(quadrants: [u8; 4]) -> Shape {
    Shape::Square(Square {
        quarters: quadrants.map(quarter),
    })
}

fn surface_shape(tops: &[u8; COLUMNS], [_, _, low, high]: [u8; FACTOR_BYTES]) -> Shape {
    Shape::Surface(Surface {
        tops: tops.map(|byte| byte & HEIGHT),
        factor: u16::from_le_bytes([low, high]),
    })
}

const fn quarter(byte: u8) -> Quarter {
    if byte & SOLID == 0 {
        Quarter::Open
    } else {
        Quarter::Solid
    }
}

#[cfg(test)]
mod tests;
