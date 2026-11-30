//! Decode Samus's two half-index tables, spritemaps and position offsets.

use super::POSE_COUNT;
use crate::rom::{AddressError, Lorom, RomAddress};
use data::pose::spritemap::{PositionOffsets, SamusSpritemaps, SpritemapIndex};

/// Bank `$92`, which holds Samus's spritemaps and their tables.
const BANK: u8 = 0x92;
/// The spritemap pointers by spritemap index.
const SPRITEMAP_POINTERS: RomAddress = RomAddress::new(BANK, 0x808D);
/// The spritemap pointers the half tables can name: the pointer table runs up to the first
/// spritemap.
const SPRITEMAP_COUNT: usize = 0x830;
/// The top half's first spritemap index by pose.
const TOP_HALVES: RomAddress = RomAddress::new(BANK, 0x9263);
/// The bottom half's first spritemap index by pose.
const BOTTOM_HALVES: RomAddress = RomAddress::new(BANK, 0x945D);
/// The landing poses' Y offsets, four frames a pose from pose 0xA4.
const LANDING_OFFSETS: RomAddress = RomAddress::new(0x90, 0x8D28);
/// The transition poses' Y offsets, two frames a pose from pose 0x35.
const TRANSITION_OFFSETS: RomAddress = RomAddress::new(0x90, 0x8D80);
/// The drained poses' Y offsets by animation frame.
const DRAINED_OFFSETS: RomAddress = RomAddress::new(0x90, 0x8DEF);
/// Why Samus's spritemaps don't decode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpritemapError {
    /// A table or a spritemap isn't in the image.
    Address(AddressError),
}

impl From<AddressError> for SpritemapError {
    fn from(error: AddressError) -> Self {
        Self::Address(error)
    }
}

/// The `count` little-endian words at `address`.
fn words(rom: Lorom<'_>, address: RomAddress, count: usize) -> Result<Vec<u16>, AddressError> {
    let bytes = rom.read(address, count.saturating_mul(2))?;
    Ok(bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&pair| u16::from_le_bytes(pair))
        .collect())
}

/// The `N` bytes at `address`.
fn bytes<const N: usize>(rom: Lorom<'_>, address: RomAddress) -> Result<[u8; N], AddressError> {
    rom.read(address, N)?
        .try_into()
        .map_err(|_| AddressError::PastEnd(address))
}

/// The tables and every spritemap they point at, from the ROM.
///
/// # Errors
///
/// [`SpritemapError`] if a table or a spritemap isn't in the image.
pub(in crate::samus) fn load(rom: Lorom<'_>) -> Result<SamusSpritemaps, SpritemapError> {
    let indices = |address| -> Result<Vec<SpritemapIndex>, AddressError> {
        Ok(words(rom, address, POSE_COUNT)?
            .into_iter()
            .map(SpritemapIndex)
            .collect())
    };
    let top = indices(TOP_HALVES)?;
    let bottom = indices(BOTTOM_HALVES)?;
    let mut targets: Vec<u16> = words(rom, SPRITEMAP_POINTERS, SPRITEMAP_COUNT)?;
    let raw = targets.clone();
    targets.retain(|&pointer| pointer != 0);
    targets.sort_unstable();
    targets.dedup();
    let maps = targets
        .iter()
        .map(|&pointer| crate::spritemap::load(rom, RomAddress::new(BANK, pointer)))
        .collect::<Result<Vec<_>, _>>()?;
    let pointers = raw
        .iter()
        .map(|&pointer| {
            (pointer != 0)
                .then(|| targets.binary_search(&pointer).ok())
                .flatten()
        })
        .collect();
    let offsets = PositionOffsets {
        landing: bytes(rom, LANDING_OFFSETS)?,
        transition: bytes(rom, TRANSITION_OFFSETS)?.map(|byte: u8| i8::from_le_bytes([byte])),
        drained: bytes(rom, DRAINED_OFFSETS)?.map(|byte: u8| i8::from_le_bytes([byte])),
    };
    Ok(SamusSpritemaps::new(top, bottom, pointers, maps, offsets))
}

#[cfg(test)]
mod tests;

// ROM sources for the data above, kept out of the public docs (the original's bank and
// RAM addresses, as the decoders use them):
// Bank `$90` log, draw Samus `$90:85E2` (<https://patrickjohnston.org/bank/90>): the top
// half's spritemap index is `[$92:9263 + pose * 2]` plus the animation frame, the bottom
// half's `[$92:945D + pose * 2]` plus the frame. Bank `$81` log, add Samus spritemap to OAM
// `$81:89AE`: the index selects a pointer from `$92:808D`, a spritemap in bank `$92`.
// Calculate Samus spritemap position `$90:8C1F`'s tables: landing `$90:8D28`, the crouching,
// standing, morphing and unmorphing transitions `$90:8D80`, and drained by a metroid
// `$90:8DEF`.
// The spritemap pointers the half tables can name: the table runs up to `$92:90ED`, the
// animation frame. The original keeps it in `$0AC8` and `$0ACA`, so it goes out unchanged.
// The original reads a zero pointer's count from `$92:0000`, low work RAM, and an
