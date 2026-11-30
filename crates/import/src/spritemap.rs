//! Spritemaps: the lists of sprites a picture is drawn from, in the format every bank's
//! spritemap routines read.
//!
//! A spritemap is a word count, then five bytes an entry,
//! `s000000x xxxxxxxx  yyyyyyyy  YXppPPPt tttttttt`: the size bit and a nine-bit X offset,
//! the Y offset, then the sprite's tile and attributes as OAM holds them (the Y and X flips,
//! the priority, the palette and a nine-bit tile).

use data::spritemap::{SpriteAttributes, SpriteSize, Spritemap, SpritemapEntry};

use crate::rom::{AddressError, Lorom, RomAddress};

/// Bytes of one spritemap entry.
const ENTRY_BYTES: usize = 5;

/// The spritemap at `address`.
///
/// # Errors
///
/// [`AddressError`] if its count or entries aren't in the image.
pub fn load(rom: Lorom<'_>, address: RomAddress) -> Result<Spritemap, AddressError> {
    let count = rom.read(address, 2)?;
    let count = usize::from(u16::from_le_bytes([
        count.first().copied().unwrap_or_default(),
        count.get(1).copied().unwrap_or_default(),
    ]));
    let start = address.advance(2).ok_or(AddressError::PastEnd(address))?;
    let bytes = rom.read(start, count.saturating_mul(ENTRY_BYTES))?;
    Ok(decode(bytes))
}

/// The entries of `bytes`, five bytes each; a partial entry at the end is dropped.
#[must_use]
fn decode(bytes: &[u8]) -> Spritemap {
    let entries = bytes
        .as_chunks::<ENTRY_BYTES>()
        .0
        .iter()
        .map(|&bytes| entry(bytes))
        .collect();
    Spritemap { entries }
}

/// The entry from its five bytes.
#[must_use]
pub(crate) const fn entry(bytes: [u8; ENTRY_BYTES]) -> SpritemapEntry {
    let [x_low, x_high, y, tile, attributes] = bytes;
    let x_word = u16::from_le_bytes([x_low, x_high]);
    // The nine-bit offset, sign-extended from bit 8.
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

// ROM sources for the data above, kept out of the public docs (the original's bank and
// RAM addresses, as the decoders use them):
// Bank `$81` log, add spritemap to OAM `$81:8A5F` (<https://patrickjohnston.org/bank/81>):
