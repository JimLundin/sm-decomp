use serde::{Deserialize, Serialize};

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

impl Checks {
    fn words(&self) -> impl Iterator<Item = u16> + '_ {
        let checks = || self.files.iter().chain([&self.spare]);
        checks()
            .map(|check| check.sum)
            .chain(checks().map(|check| check.complement))
    }

    fn read(words: &mut impl Iterator<Item = u16>) -> Self {
        let sums: [u16; CHECK_ENTRIES] = take(words);
        let complements: [u16; CHECK_ENTRIES] = take(words);
        let [file_sums @ .., sum] = sums;
        let [file_complements @ .., complement] = complements;
        let mut files = file_sums
            .into_iter()
            .zip(file_complements)
            .map(|(checksum, inverse)| Check {
                sum: checksum,
                complement: inverse,
            });
        Self {
            files: std::array::from_fn(|_| files.next().unwrap_or_default()),
            spare: Check { sum, complement },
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

fn take<const N: usize>(words: &mut impl Iterator<Item = u16>) -> [u16; N] {
    std::array::from_fn(|_| words.next().unwrap_or_default())
}

impl SaveRam {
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
