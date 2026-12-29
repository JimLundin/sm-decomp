use serde::{Deserialize, Serialize};
use types::file_select::Slot;

pub const SAVE_RAM_BYTES: usize = 0x2000;

pub const SAVE_FILES: usize = 3;

pub const SAVE_FILE_WORDS: usize = 0x32e;

const SAVE_RAM_WORDS: usize = SAVE_RAM_BYTES / 2;

const CHECK_ENTRIES: usize = SAVE_FILES + 1;
const CHECKS_WORDS: usize = 2 * CHECK_ENTRIES;

pub const UNUSED_WORDS: usize = SAVE_RAM_WORDS - 2 * CHECKS_WORDS - SAVE_FILES * SAVE_FILE_WORDS;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct SaveFile(#[serde(with = "serde_big_array::BigArray")] pub [u16; SAVE_FILE_WORDS]);

impl Default for SaveFile {
    fn default() -> Self {
        Self([0; SAVE_FILE_WORDS])
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Check {
    pub sum: u16,
    pub complement: u16,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Checks {
    pub files: [Check; SAVE_FILES],
    pub spare: Check,
}

struct CheckPlane {
    first: u16,
    second: u16,
    third: u16,
    spare: u16,
}

impl CheckPlane {
    const fn from_words(words: [u16; CHECK_ENTRIES]) -> Self {
        let [first, second, third, spare] = words;
        Self {
            first,
            second,
            third,
            spare,
        }
    }

    const fn file(&self, slot: Slot) -> u16 {
        match slot {
            Slot::First => self.first,
            Slot::Second => self.second,
            Slot::Third => self.third,
        }
    }
}

impl Checks {
    fn words(&self) -> Vec<u16> {
        let checks = || self.files.iter().chain([&self.spare]);
        checks()
            .map(|check| check.sum)
            .chain(checks().map(|check| check.complement))
            .collect()
    }

    fn read(words: &mut std::slice::Iter<'_, u16>) -> Self {
        let sums = CheckPlane::from_words(take(words));
        let complements = CheckPlane::from_words(take(words));
        Self {
            files: [Slot::First, Slot::Second, Slot::Third].map(|slot| Check {
                sum: sums.file(slot),
                complement: complements.file(slot),
            }),
            spare: Check {
                sum: sums.spare,
                complement: complements.spare,
            },
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unused(#[serde(with = "serde_big_array::BigArray")] pub [u16; UNUSED_WORDS]);

impl Default for Unused {
    fn default() -> Self {
        Self([0; UNUSED_WORDS])
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SaveRam {
    pub checks: Checks,
    pub files: [SaveFile; SAVE_FILES],
    pub unused: Unused,
    pub mirror: Checks,
}

fn take<const N: usize>(words: &mut std::slice::Iter<'_, u16>) -> [u16; N] {
    std::array::from_fn(|_| words.next().copied().unwrap_or_default())
}

impl SaveRam {
    #[must_use]
    pub fn from_bytes(bytes: &[u8; SAVE_RAM_BYTES]) -> Self {
        let (pairs, _) = bytes.as_chunks::<2>();
        let decoded: Vec<u16> = pairs.iter().map(|&pair| u16::from_le_bytes(pair)).collect();
        let mut words = decoded.iter();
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

    #[must_use]
    pub fn to_bytes(&self) -> [u8; SAVE_RAM_BYTES] {
        let Self {
            checks,
            files,
            unused: Unused(unused),
            mirror,
        } = self;
        let words = checks
            .words()
            .into_iter()
            .chain(
                files
                    .iter()
                    .flat_map(|SaveFile(words)| words.iter().copied()),
            )
            .chain(unused.iter().copied())
            .chain(mirror.words());
        let mut bytes = words.flat_map(u16::to_le_bytes);
        core::array::from_fn(|_| bytes.next().unwrap_or_default())
    }
}

#[cfg(test)]
mod tests;
