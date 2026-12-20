use sha2::{Digest as _, Sha256};

#[cfg(test)]
pub(crate) fn test_rom_path() -> std::path::PathBuf {
    let Some(path) = std::env::var_os("SM_ROM") else {
        return std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rom/sm.smc");
    };
    path.into()
}

#[cfg(test)]
pub(crate) fn write_test_words(image: &mut [u8], address: RomAddress, words: &[u16]) {
    let start = Lorom::new(image).file_offset(address).unwrap();
    for (bytes, word) in image[start..].as_chunks_mut::<2>().0.iter_mut().zip(words) {
        bytes.copy_from_slice(&word.to_le_bytes());
    }
}

const BANK_BYTES: usize = 0x8000;

pub use data::address::RomAddress;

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
    image: Box<[u8]>,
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
        if image.len() != Self::SIZE {
            return Err(RomError::Size(image.len()));
        }
        let hash: [u8; 32] = Sha256::digest(&image).into();
        if hash != Self::SHA256 {
            return Err(RomError::Hash(hash));
        }
        Ok(Self {
            image: image.into_boxed_slice(),
        })
    }

    #[must_use]
    pub fn lorom(&self) -> Lorom<'_> {
        Lorom::new(&self.image)
    }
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
        if address.offset < 0x8000 {
            return Err(AddressError::NotRom(address));
        }
        let offset = usize::from(address.bank & 0x7f)
            .wrapping_mul(BANK_BYTES)
            .wrapping_add(usize::from(address.offset & 0x7fff));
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
