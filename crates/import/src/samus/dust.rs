//! Import the single-sprite clip for wall-jump dust.

use crate::reader::{Reader, Refused, Why};
use crate::rom::{Lorom, RomAddress};
use core::num::NonZeroU16;
use data::assets::samus::WallJumpDustArt;
use data::spritemap::SpriteAttributes;

const LOOKS: RomAddress = RomAddress::new(0x90, 0x8c17);
const INITIAL_CLOCK: RomAddress = RomAddress::new(0x91, 0xfa9d);
const FOLLOWING_CLOCKS: RomAddress = RomAddress::new(0x90, 0x8bdf);

/// Read the four dust looks and their positive display durations.
///
/// # Errors
/// Returns a fault for incomplete content or a look with no visible drawing visits.
pub fn import(rom: Lorom<'_>) -> Result<WallJumpDustArt, Refused> {
    let read = Reader::new(rom, "wall-jump dust looks");
    let looks = read
        .word_array::<4>(LOOKS)?
        .map(SpriteAttributes::from_word);
    let read = read.record("wall-jump dust durations");
    let initial = read.word(INITIAL_CLOCK)?;
    let [second, third, fourth] = read.word_array(FOLLOWING_CLOCKS)?;
    let positive = |time| NonZeroU16::new(time).ok_or_else(|| read.refused(Why::Range));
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

#[cfg(test)]
mod tests;
