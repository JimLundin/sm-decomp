//! The cartridge's battery-backed save RAM.
//!
//! It holds three save files and two copies of their checksum pairs.
//!
//! The image is the battery file's byte layout read as little-endian words, in order: the
//! checks, the three files, a stretch the save code never touches, and the checks' mirror.
//! A file's contents stay opaque words at this encoding boundary.

use serde::{Deserialize, Serialize};

/// The save RAM's size in bytes.
pub const SAVE_RAM_BYTES: usize = 0x2000;

/// The save files.
pub const SAVE_FILES: usize = 3;

/// A save file's words: the copy of the file's work RAM the save code takes.
pub const SAVE_FILE_WORDS: usize = 0x32e;

/// The image's words.
const SAVE_RAM_WORDS: usize = SAVE_RAM_BYTES / 2;

/// Words in one copy of the checks: a sum and a complement per file and a fourth pair, so
/// each column is four words wide.
const CHECKS_WORDS: usize = 2 * (SAVE_FILES + 1);

/// The words between the last file and the mirrored checks.
pub const UNUSED_WORDS: usize = SAVE_RAM_WORDS - 2 * CHECKS_WORDS - SAVE_FILES * SAVE_FILE_WORDS;

/// One save file's words, as the save code copies them out of work RAM.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct SaveFile(#[serde(with = "serde_big_array::BigArray")] pub [u16; SAVE_FILE_WORDS]);

impl Default for SaveFile {
    fn default() -> Self {
        Self([0; SAVE_FILE_WORDS])
    }
}

/// A file's check: its checksum and the checksum's complement.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Check {
    /// The checksum the save stored.
    pub sum: u16,
    /// Its complement.
    pub complement: u16,
}

/// One copy of the checks.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Checks {
    /// Each file's check.
    pub files: [Check; SAVE_FILES],
    /// The fourth pair of each column, which no save writes; kept so the image round-trips.
    pub spare: Check,
}

impl Checks {
    /// The checks' words in image order: the sums column, then the complements column.
    fn words(&self) -> impl Iterator<Item = u16> + '_ {
        let checks = || self.files.iter().chain([&self.spare]);
        checks()
            .map(|check| check.sum)
            .chain(checks().map(|check| check.complement))
    }

    fn read(words: &mut impl Iterator<Item = u16>) -> Self {
        let sums: [u16; SAVE_FILES + 1] = take(words);
        let complements: [u16; SAVE_FILES + 1] = take(words);
        let check = |index: usize| Check {
            sum: sums.get(index).copied().unwrap_or_default(),
            complement: complements.get(index).copied().unwrap_or_default(),
        };
        Self {
            files: std::array::from_fn(check),
            spare: check(SAVE_FILES),
        }
    }
}

/// The words no save or load touches.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unused(#[serde(with = "serde_big_array::BigArray")] pub [u16; UNUSED_WORDS]);

impl Default for Unused {
    fn default() -> Self {
        Self([0; UNUSED_WORDS])
    }
}

/// The save RAM.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SaveRam {
    /// The checks.
    pub checks: Checks,
    /// The files.
    pub files: [SaveFile; SAVE_FILES],
    /// What lies between the files and the mirror.
    pub unused: Unused,
    /// The checks again, which the load falls back on when the first copy doesn't match.
    pub mirror: Checks,
}

/// The next `N` words; an exhausted iterator gives zeros, which the fixed image size rules out.
fn take<const N: usize>(words: &mut impl Iterator<Item = u16>) -> [u16; N] {
    std::array::from_fn(|_| words.next().unwrap_or_default())
}

impl SaveRam {
    /// The save RAM a battery image holds.
    #[must_use]
    pub fn from_bytes(bytes: &[u8; SAVE_RAM_BYTES]) -> Self {
        let mut words = bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair));
        let checks = Checks::read(&mut words);
        let files = std::array::from_fn(|_| SaveFile(take(&mut words)));
        let unused = Unused(take(&mut words));
        let mirror = Checks::read(&mut words);
        Self {
            checks,
            files,
            unused,
            mirror,
        }
    }

    /// The battery image, byte for byte as [`Self::from_bytes`] read it.
    #[must_use]
    pub fn to_bytes(&self) -> [u8; SAVE_RAM_BYTES] {
        let words = self
            .checks
            .words()
            .chain(self.files.iter().flat_map(|file| file.0))
            .chain(self.unused.0)
            .chain(self.mirror.words());
        let mut bytes = [0; SAVE_RAM_BYTES];
        bytes
            .as_chunks_mut::<2>()
            .0
            .iter_mut()
            .zip(words)
            .for_each(|(pair, word)| *pair = word.to_le_bytes());
        bytes
    }
}

#[cfg(test)]
mod tests;
