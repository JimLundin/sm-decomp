//! Named reads of original content and the records that own those reads.

use crate::compression::decompress;
use crate::rom::{AddressError, Lorom};
use data::assets::art::{Cell, Colour, RowColours, TileSheet};
use data::spritemap::Spritemap;

pub use crate::art::Depth;

pub use crate::rom::RomAddress as Place;

/// Why a named record cannot be imported.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    /// The content kind and record being read.
    pub record: String,
    /// The reason for refusing the record.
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

    /// Identify the containing record while retaining the name of the failed part.
    #[must_use]
    pub fn in_record(self, parent: &str) -> Self {
        Self {
            record: format!("{parent} {}", self.record),
            why: self.why,
        }
    }
}

/// The kind of fault found while importing a record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// A read outside the image.
    Outside,
    /// A record whose structure the importer cannot represent.
    Layout,
    /// A pointer, code or identifier the importer does not recognize.
    Unknown,
    /// A value outside the supported range.
    Range,
    /// A stream that does not decompress.
    Compressed,
}

/// A view of the image scoped to the record being imported.
#[derive(Clone, Copy)]
pub struct Reader<'a> {
    rom: Lorom<'a>,
    record: &'a str,
}

impl<'a> Reader<'a> {
    #[must_use]
    pub const fn new(rom: Lorom<'a>, record: &'a str) -> Self {
        Self { rom, record }
    }

    /// Read another record from the same image.
    #[must_use]
    pub const fn record<'b>(self, record: &'b str) -> Reader<'b>
    where
        'a: 'b,
    {
        Reader::new(self.rom, record)
    }

    #[must_use]
    pub fn refused(self, why: Why) -> Refused {
        Refused::new(self.record, why)
    }

    /// Read a little-endian word.
    ///
    pub(crate) const fn name(self) -> &'a str {
        self.record
    }

    /// # Errors
    /// Refuses a word extending outside the image.
    pub fn word(self, at: Place) -> Result<u16, Refused> {
        Ok(u16::from_le_bytes(self.array(at)?))
    }

    /// # Errors
    /// Refuses a word table extending outside the image.
    pub fn words(self, at: Place, count: usize) -> Result<Vec<u16>, Refused> {
        Ok(self.word_values(at, count)?.collect())
    }

    fn word_values(
        self,
        at: Place,
        count: usize,
    ) -> Result<impl Iterator<Item = u16> + 'a, Refused> {
        Ok(self
            .bytes(at, count.saturating_mul(2))?
            .as_chunks::<2>()
            .0
            .iter()
            .copied()
            .map(u16::from_le_bytes))
    }

    /// # Errors
    /// Refuses a fixed-size word table extending outside the image.
    pub fn word_array<const N: usize>(self, at: Place) -> Result<[u16; N], Refused> {
        crate::art::words(self.bytes(at, N.saturating_mul(2))?)
            .ok_or_else(|| self.refused(Why::Outside))
    }

    /// # Errors
    /// Refuses an array extending outside the image.
    pub fn array<const N: usize>(self, at: Place) -> Result<[u8; N], Refused> {
        self.bytes(at, N)?
            .first_chunk()
            .copied()
            .ok_or_else(|| self.refused(Why::Outside))
    }

    /// # Errors
    /// Refuses a byte outside the image.
    pub fn byte(self, at: Place) -> Result<u8, Refused> {
        let [byte] = self.array(at)?;
        Ok(byte)
    }

    /// Read a contiguous range of bytes.
    ///
    /// # Errors
    /// Refuses a range outside the image.
    pub fn bytes(self, at: Place, count: usize) -> Result<&'a [u8], Refused> {
        self.rom
            .read(at, count)
            .map_err(|error| self.address_fault(error))
    }

    /// Advance within the bank that contains the record.
    ///
    /// # Errors
    /// Refuses an offset past the end of the bank.
    pub fn advance(self, at: Place, count: usize) -> Result<Place, Refused> {
        at.advance(count).ok_or_else(|| self.refused(Why::Outside))
    }

    /// Read a word preceded by the expected instruction byte.
    ///
    /// # Errors
    /// Refuses an unknown instruction or a read outside the image.
    pub fn operand(self, at: Place, opcode: u8) -> Result<u16, Refused> {
        if self.bytes(at, 1)? != [opcode] {
            return Err(self.refused(Why::Unknown));
        }
        self.word(self.advance(at, 1)?)
    }

    /// # Errors
    /// Refuses a range outside the image or a colour wider than 15 bits.
    pub fn colours<const N: usize>(self, at: Place) -> Result<[Colour; N], Refused> {
        crate::art::colours(self.bytes(at, N.saturating_mul(2))?)
            .ok_or_else(|| self.refused(Why::Range))
    }

    /// # Errors
    /// Refuses a palette outside the image or a colour wider than 15 bits.
    pub fn palette(self, at: Place) -> Result<RowColours, Refused> {
        self.colours(at).map(RowColours)
    }

    /// # Errors
    /// Refuses a tilemap range outside the image.
    pub fn cells(self, at: Place, count: usize) -> Result<Vec<Cell>, Refused> {
        Ok(self.word_values(at, count)?.map(crate::art::cell).collect())
    }

    /// # Errors
    /// Refuses a sheet extending outside the image.
    pub fn sheet(self, at: Place, depth: Depth, tiles: usize) -> Result<TileSheet, Refused> {
        let bytes = self.bytes(at, tiles.saturating_mul(depth.tile_bytes()))?;
        crate::art::sheet(bytes, depth).ok_or_else(|| self.refused(Why::Layout))
    }

    /// # Errors
    /// Refuses a map extending outside the image.
    pub fn spritemap(self, at: Place) -> Result<Spritemap, Refused> {
        let count = usize::from(self.word(at)?);
        let first = self.advance(at, 2)?;
        let bytes = self.bytes(first, count.saturating_mul(crate::spritemap::ENTRY_BYTES))?;
        Ok(crate::spritemap::decode(bytes))
    }

    /// # Errors
    /// Refuses an address outside the image or an invalid stream.
    pub fn decompressed(self, at: Place) -> Result<Vec<u8>, Refused> {
        Ok(decompress(self.tail(at)?)
            .map_err(|_| self.refused(Why::Compressed))?
            .bytes)
    }

    pub(crate) fn tail(self, at: Place) -> Result<&'a [u8], Refused> {
        self.rom.from(at).map_err(|error| self.address_fault(error))
    }

    fn address_fault(self, error: AddressError) -> Refused {
        self.refused(match error {
            AddressError::NotRom(_) => Why::Unknown,
            AddressError::PastEnd(_) => Why::Outside,
        })
    }
}
