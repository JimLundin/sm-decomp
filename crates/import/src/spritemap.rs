use data::spritemap::{SpriteAttributes, SpriteSize, Spritemap, SpritemapEntry};

use crate::reader::{Reader, Refused};
use crate::rom::{Lorom, RomAddress};

pub(crate) const ENTRY_BYTES: usize = 5;

pub fn load(rom: Lorom<'_>, address: RomAddress) -> Result<Spritemap, Refused> {
    Reader::new(rom, "spritemap").spritemap(address)
}

#[must_use]
pub(crate) fn decode(bytes: &[u8]) -> Spritemap {
    let entries = bytes
        .as_chunks::<ENTRY_BYTES>()
        .0
        .iter()
        .map(|&bytes| entry(bytes))
        .collect();
    Spritemap { entries }
}

#[must_use]
pub(crate) const fn entry(bytes: [u8; ENTRY_BYTES]) -> SpritemapEntry {
    let [x_low, x_high, y, tile, attributes] = bytes;
    let x_word = u16::from_le_bytes([x_low, x_high]);
    let x = i16::from_le_bytes((x_word << 7).to_le_bytes()) >> 7;
    SpritemapEntry {
        x,
        y,
        size: if x_word & 0x8000 == 0 {
            SpriteSize::Small
        } else {
            SpriteSize::Large
        },
        attributes: SpriteAttributes::from_word(u16::from_le_bytes([tile, attributes])),
    }
}

#[cfg(test)]
mod tests;
