use sha2::{Digest as _, Sha256};

#[cfg(test)]
fn test_rom_path() -> std::path::PathBuf {
    let Some(path) = std::env::var_os("SM_ROM") else {
        return std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rom/sm.smc");
    };
    path.into()
}

#[cfg(test)]
pub(crate) fn required_rom() -> Rom {
    let image = std::fs::read(test_rom_path()).expect("reading the player's ROM");
    Rom::new(image)
        .map_err(|_| "unsupported ROM")
        .expect("expected the supported player ROM")
}

#[cfg(test)]
pub(crate) fn test_image() -> Vec<u8> {
    required_rom().image
}

#[cfg(test)]
pub(crate) struct TestPatch {
    start: usize,
    bytes: Vec<u8>,
}

#[cfg(test)]
impl TestPatch {
    pub(crate) fn bytes(start: usize, bytes: &[u8]) -> Self {
        Self {
            start,
            bytes: bytes.to_vec(),
        }
    }

    pub(crate) fn at(address: RomAddress, bytes: &[u8]) -> Self {
        Self::bytes(test_offset(address), bytes)
    }

    pub(crate) fn words(address: RomAddress, words: &[u16]) -> Self {
        Self::file_words(test_offset(address), words)
    }

    pub(crate) fn file_words(start: usize, words: &[u16]) -> Self {
        Self {
            start,
            bytes: words.iter().flat_map(|word| word.to_le_bytes()).collect(),
        }
    }

    fn byte(&self, offset: usize) -> Option<u8> {
        self.bytes.get(offset.checked_sub(self.start)?).copied()
    }
}

#[cfg(test)]
pub(crate) fn test_offset(address: RomAddress) -> usize {
    lorom_offset(address).expect("a ROM test address")
}

#[cfg(test)]
fn patched_byte(patches: &[TestPatch], offset: usize) -> Option<u8> {
    patches.iter().rev().find_map(|patch| patch.byte(offset))
}

#[cfg(test)]
pub(crate) fn patched_image(image: &[u8], patches: &[TestPatch]) -> Vec<u8> {
    image
        .iter()
        .enumerate()
        .map(|(offset, &byte)| patched_byte(patches, offset).unwrap_or(byte))
        .collect()
}

#[cfg(test)]
pub(crate) fn blank_image(size: usize, patches: &[TestPatch]) -> Vec<u8> {
    (0..size)
        .map(|offset| patched_byte(patches, offset).unwrap_or(0))
        .collect()
}

const BANK_BYTES: usize = 0x8000;

#[derive(
    serde::Serialize,
    Clone,
    Copy,
    Debug,
    Default,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    serde::Deserialize,
)]
pub struct RomAddress {
    pub bank: u8,
    pub offset: u16,
}

impl RomAddress {
    #[must_use]
    pub const fn new(bank: u8, offset: u16) -> Self {
        Self { bank, offset }
    }

    #[must_use]
    pub fn long(self) -> u32 {
        (u32::from(self.bank) << 16) | u32::from(self.offset)
    }

    #[must_use]
    pub fn advance(self, count: usize) -> Option<Self> {
        let offset = u16::try_from(count)
            .ok()
            .and_then(|length| self.offset.checked_add(length))?;
        Some(Self { offset, ..self })
    }
}

pub(crate) const fn address_from_long([low, high, bank]: [u8; 3]) -> RomAddress {
    RomAddress::new(bank, u16::from_le_bytes([low, high]))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddressError {
    NotRom(RomAddress),
    PastEnd(RomAddress),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RomError {
    Size(usize),
    Hash([u8; 32]),
}

#[derive(Clone, PartialEq, Eq)]
pub struct Rom {
    image: Vec<u8>,
}

impl core::fmt::Debug for Rom {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Rom")
            .field("bytes", &self.image.len())
            .finish()
    }
}

impl Rom {
    pub const SIZE: usize = 0x30_0000;
    pub const SHA256: [u8; 32] = [
        0x12, 0xb7, 0x7c, 0x4b, 0xc9, 0xc1, 0x83, 0x2c, 0xee, 0x88, 0x81, 0x24, 0x46, 0x59, 0x06,
        0x5e, 0xe1, 0xd8, 0x4c, 0x70, 0xc3, 0xd2, 0x9e, 0x6e, 0xaf, 0x92, 0xe6, 0x79, 0x8c, 0xc2,
        0xca, 0x72,
    ];

    pub fn new(image: Vec<u8>) -> Result<Self, RomError> {
        if image.len() == Self::SIZE {
            Ok(())
        } else {
            Err(RomError::Size(image.len()))
        }?;
        let hash: [u8; 32] = Sha256::digest(&image).into();
        if hash == Self::SHA256 {
            Ok(Self { image })
        } else {
            Err(RomError::Hash(hash))
        }
    }

    #[must_use]
    pub fn lorom(&self) -> Lorom<'_> {
        Lorom::new(&self.image)
    }
}

fn lorom_offset(address: RomAddress) -> Result<usize, AddressError> {
    if address.offset < 0x8000 {
        Err(AddressError::NotRom(address))
    } else {
        Ok(())
    }?;
    let bank = usize::from(address.bank & 0x7f);
    let in_bank = usize::from(address.offset & 0x7fff);
    Ok((bank << BANK_BYTES.trailing_zeros()) | in_bank)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lorom<'a> {
    image: &'a [u8],
}

impl<'a> Lorom<'a> {
    #[must_use]
    pub const fn new(image: &'a [u8]) -> Self {
        Self { image }
    }

    pub fn file_offset(self, address: RomAddress) -> Result<usize, AddressError> {
        let offset = lorom_offset(address)?;
        if offset < self.image.len() {
            Ok(offset)
        } else {
            Err(AddressError::PastEnd(address))
        }
    }

    pub fn from(self, address: RomAddress) -> Result<&'a [u8], AddressError> {
        let offset = self.file_offset(address)?;
        self.image
            .get(offset..)
            .ok_or(AddressError::PastEnd(address))
    }

    pub fn read(self, address: RomAddress, count: usize) -> Result<&'a [u8], AddressError> {
        self.from(address)?
            .get(..count)
            .ok_or(AddressError::PastEnd(address))
    }
}

#[cfg(test)]
mod tests;
