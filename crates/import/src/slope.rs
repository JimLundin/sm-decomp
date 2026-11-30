//! Read the slope surfaces, speed factors and square quadrants.

use crate::reader::{Reader, Refused};
use crate::rom::{Lorom, RomAddress};
use data::level::slope::{COLUMNS, SHAPES, SQUARE_SHAPES, Slopes, Square, Surface};

/// The surface heights: 32 shapes of 16 bytes, one per pixel column.
const SURFACES: RomAddress = RomAddress::new(0x94, 0x8B2B);
/// The slope X speed modifiers: 32 entries of two words, the factor second.
const FACTORS: RomAddress = RomAddress::new(0x94, 0x8586);
/// The square slopes: five shapes of four quadrant bytes.
const SQUARES: RomAddress = RomAddress::new(0x94, 0x8E54);

/// Bytes a factor entry takes: the unused speed modifier, then the factor.
const FACTOR_BYTES: usize = 4;
/// A quadrant byte with this bit set is solid (the collision tests it with `BMI`).
const SOLID: u8 = 0x80;
/// The surface height's bits (`AND #$001F`).
const HEIGHT: u8 = 0x1f;

/// The shapes in the ROM.
///
/// # Errors
///
/// [`Refused`] when a table is outside the image.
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

/// The shapes in the three tables' bytes; a short table leaves its last shapes empty.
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

// ROM sources for the data above, kept out of the public docs (the original's bank and
// RAM addresses, as the decoders use them):
// Bank `$94` log (<https://patrickjohnston.org/bank/94>): shapes 0-4 are the square slopes,
// a block of four solid or empty quadrants (`$94:8E54`); shapes 5-1F the non-square ones,
// a surface height for each pixel column (`$94:8B2B`, "slope top Y offset by X pixel") and a
// factor that scales a walk along them (`$94:8586`, the second word of each entry).
// The slope X speed modifiers: 32 entries of two words, the factor second (`$94:8588`).
// A slope shape as the collision dispatches on it (`$94:8FBB`, `$94:8FDA`: shapes below 5
