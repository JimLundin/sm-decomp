use crate::reader::{Reader, Refused, Why};
use crate::rom::{Lorom, RomAddress};
use core::num::NonZeroU16;
use data::assets::samus::WallJumpDustArt;
use data::spritemap::SpriteAttributes;

const LOOKS: RomAddress = RomAddress::new(0x90, 0x8c17);
const INITIAL_CLOCK: RomAddress = RomAddress::new(0x91, 0xfa9d);
const FOLLOWING_CLOCKS: RomAddress = RomAddress::new(0x90, 0x8bdf);

pub fn import(rom: Lorom<'_>) -> Result<WallJumpDustArt, Refused> {
    let read = Reader::new(rom, "wall-jump dust looks");
    let looks = read
        .word_array::<4>(LOOKS)?
        .map(SpriteAttributes::from_word);
    let dust_reader = read.record("wall-jump dust durations");
    let initial = dust_reader.word(INITIAL_CLOCK)?;
    let [second, third, fourth] = dust_reader.word_array(FOLLOWING_CLOCKS)?;
    let positive = |time| NonZeroU16::new(time).ok_or_else(|| dust_reader.refused(Why::Range));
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
