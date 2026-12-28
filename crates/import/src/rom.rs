use sha2::{Digest, Sha256};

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
    required_rom().image.into_vec()
}

#[cfg(test)]
pub(crate) fn write_test_bytes(image: &mut [u8], offset: usize, bytes: &[u8]) {
    image[offset..][..bytes.len()].copy_from_slice(bytes);
}

#[cfg(test)]
pub(crate) fn write_test_words(image: &mut [u8], address: RomAddress, words: &[u16]) {
    let start = Lorom::new(image).file_offset(address).unwrap();
    let mut bytes = &mut image[start..];
    for word in words {
        let (target, rest) = bytes
            .split_first_chunk_mut::<2>()
            .expect("room for a test word");
        *target = word.to_le_bytes();
        bytes = rest;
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
    pub const SHA256: [u8; 32] = data::cache::ROM_SHA256;

    pub fn new(image: Vec<u8>) -> Result<Self, RomError> {
        if image.len() == Self::SIZE {
            Ok(())
        } else {
            Err(RomError::Size(image.len()))
        }?;
        let hash: [u8; 32] = Sha256::digest(&image).into();
        if hash == Self::SHA256 {
            Ok(Self {
                image: image.into_boxed_slice(),
            })
        } else {
            Err(RomError::Hash(hash))
        }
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
            Err(AddressError::NotRom(address))
        } else {
            Ok(())
        }?;
        let bank = usize::from(address.bank & 0x7f);
        let in_bank = usize::from(address.offset & 0x7fff);
        let offset = (bank << BANK_BYTES.trailing_zeros()) | in_bank;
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
