use crate::compression::decompress;
use crate::rom::{AddressError, Lorom};
use crate::spritemap::{self, ENTRY_BYTES};
use data::assets::art::{Cell, Colour, RowColours, TileSheet};
use data::spritemap::Spritemap;

pub use crate::art::Depth;

pub use crate::rom::RomAddress;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    pub record: String,
    pub why: Why,
}

impl Refused {
    #[must_use]
    pub fn new(record: &str, why: Why) -> Self {
        Self {
            record: record.to_owned(),
            why,
        }
    }

    #[must_use]
    pub fn in_record(self, parent: &str) -> Self {
        Self {
            record: format!("{parent} {}", self.record),
            why: self.why,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    Outside,
    Layout,
    Unknown,
    Range,
    Compressed,
}

#[derive(Clone, Copy)]
pub struct Reader<'a> {
    rom: Lorom<'a>,
    record: &'a str,
}

pub(crate) fn complete_records<T, const WIDTH: usize>(items: &[T]) -> Option<&[[T; WIDTH]]> {
    match items.as_chunks() {
        (records, []) => Some(records),
        _ => None,
    }
}

pub(crate) fn word_rows<const WORDS: usize>(bytes: &[u8]) -> Option<&[[[u8; 2]; WORDS]]> {
    complete_records(complete_records(bytes)?)
}

impl<'a> Reader<'a> {
    #[must_use]
    pub const fn new(rom: Lorom<'a>, record: &'a str) -> Self {
        Self { rom, record }
    }

    #[must_use]
    pub const fn record(self, record: &'a str) -> Self {
        Self::new(self.rom, record)
    }

    #[must_use]
    pub fn refused(self, why: Why) -> Refused {
        Refused::new(self.record, why)
    }

    pub fn word(self, at: RomAddress) -> Result<u16, Refused> {
        Ok(u16::from_le_bytes(self.array(at)?))
    }

    pub fn words(self, at: RomAddress, count: usize) -> Result<Vec<u16>, Refused> {
        Ok(self
            .records(at, count)?
            .iter()
            .copied()
            .map(u16::from_le_bytes)
            .collect())
    }

    pub fn word_array<const N: usize>(self, at: RomAddress) -> Result<[u16; N], Refused> {
        crate::art::words(self.bytes(at, N.saturating_mul(2))?)
            .ok_or_else(|| self.refused(Why::Outside))
    }

    pub fn array<const N: usize>(self, at: RomAddress) -> Result<[u8; N], Refused> {
        self.tail(at)?
            .first_chunk()
            .copied()
            .ok_or_else(|| self.refused(Why::Outside))
    }

    pub fn byte(self, at: RomAddress) -> Result<u8, Refused> {
        let [byte] = self.array(at)?;
        Ok(byte)
    }

    pub fn bytes(self, at: RomAddress, count: usize) -> Result<&'a [u8], Refused> {
        self.rom
            .read(at, count)
            .map_err(|error| self.address_fault(error))
    }

    pub(crate) fn records<const N: usize>(
        self,
        at: RomAddress,
        count: usize,
    ) -> Result<&'a [[u8; N]], Refused> {
        complete_records(self.bytes(at, count.saturating_mul(N))?)
            .ok_or_else(|| self.refused(Why::Layout))
    }

    pub fn advance(self, at: RomAddress, count: usize) -> Result<RomAddress, Refused> {
        at.advance(count).ok_or_else(|| self.refused(Why::Outside))
    }

    pub fn operand(self, at: RomAddress, opcode: u8) -> Result<u16, Refused> {
        if self.bytes(at, 1)? == [opcode] {
            self.word(self.advance(at, 1)?)
        } else {
            Err(self.refused(Why::Unknown))
        }
    }

    pub fn colours<const N: usize>(self, at: RomAddress) -> Result<[Colour; N], Refused> {
        crate::art::colours(self.bytes(at, N.saturating_mul(2))?)
            .ok_or_else(|| self.refused(Why::Range))
    }

    pub fn palette(self, at: RomAddress) -> Result<RowColours, Refused> {
        self.colours(at).map(RowColours)
    }

    pub fn cells(self, at: RomAddress, count: usize) -> Result<Vec<Cell>, Refused> {
        Ok(self
            .words(at, count)?
            .into_iter()
            .map(crate::art::cell)
            .collect())
    }

    pub fn sheet(self, at: RomAddress, depth: Depth, tiles: usize) -> Result<TileSheet, Refused> {
        let bytes = self.bytes(at, tiles.saturating_mul(depth.tile_bytes()))?;
        crate::art::sheet(bytes, depth).ok_or_else(|| self.refused(Why::Layout))
    }

    pub fn spritemap(self, at: RomAddress) -> Result<Spritemap, Refused> {
        let count = usize::from(self.word(at)?);
        let first = self.advance(at, 2)?;
        let entries = self.records::<ENTRY_BYTES>(first, count)?;
        Ok(spritemap::decode(entries))
    }

    pub fn decompressed(self, at: RomAddress) -> Result<Vec<u8>, Refused> {
        Ok(decompress(self.tail(at)?)
            .map_err(|_| self.refused(Why::Compressed))?
            .bytes)
    }

    pub(crate) fn tail(self, at: RomAddress) -> Result<&'a [u8], Refused> {
        self.rom.from(at).map_err(|error| self.address_fault(error))
    }

    fn address_fault(self, error: AddressError) -> Refused {
        self.refused(match error {
            AddressError::NotRom(_) => Why::Unknown,
            AddressError::PastEnd(_) => Why::Outside,
        })
    }
}
