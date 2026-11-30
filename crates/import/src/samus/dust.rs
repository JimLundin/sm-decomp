//! Import the single-sprite clip for wall-jump dust.

use crate::rom::{AddressError, Lorom, RomAddress};
use core::num::NonZeroU16;
use data::assets::samus::WallJumpDustArt;
use data::spritemap::SpriteAttributes;

const LOOKS: RomAddress = RomAddress::new(0x90, 0x8c17);
const INITIAL_CLOCK: RomAddress = RomAddress::new(0x91, 0xfa9d);
const FOLLOWING_CLOCKS: RomAddress = RomAddress::new(0x90, 0x8bdf);

/// Why the dust clip could not be admitted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportError {
    /// An attribute or duration lies outside the image.
    Address(AddressError),
    /// A look has no visible drawing visits.
    EmptyLook,
}

impl From<AddressError> for ImportError {
    fn from(error: AddressError) -> Self {
        Self::Address(error)
    }
}

/// Read the four dust looks and their positive display durations.
///
/// # Errors
/// Returns a fault for incomplete content or a look with no visible drawing visits.
pub fn import(rom: Lorom<'_>) -> Result<WallJumpDustArt, ImportError> {
    let looks = words(rom, LOOKS)?.map(SpriteAttributes::from_word);
    let [initial] = words(rom, INITIAL_CLOCK)?;
    let [second, third, fourth] = words(rom, FOLLOWING_CLOCKS)?;
    let positive = |time| NonZeroU16::new(time).ok_or(ImportError::EmptyLook);
    // Creation spends a tick on the initial clock before the first visible visit.
    let first = positive(initial.saturating_sub(1))?;
    Ok(WallJumpDustArt {
        looks,
        visits: [
            first,
            positive(second)?,
            positive(third)?,
            positive(fourth)?,
        ],
    })
}

fn words<const N: usize>(rom: Lorom<'_>, start: RomAddress) -> Result<[u16; N], AddressError> {
    let bytes = rom.read(start, N.saturating_mul(2))?;
    let words: [[u8; 2]; N] = bytes
        .as_chunks::<2>()
        .0
        .try_into()
        .map_err(|_| AddressError::PastEnd(start))?;
    Ok(words.map(u16::from_le_bytes))
}

#[cfg(test)]
mod tests;
