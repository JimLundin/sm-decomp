//! Import the cartridge's completion marks and packed map order.

use crate::rom::{AddressError, Lorom, RomAddress};
use data::save_files::{CompletionMark, Layout, MAP_AREAS, MARK_BYTES, PACKED_BYTES};

/// A missing or malformed save-format asset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportFault {
    /// The ROM data is missing.
    Address(AddressError),
    /// The two marks are indistinguishable.
    CompletionMarks,
    /// The area lists do not fill the packed map.
    ProjectionLength,
}

/// Read format data from the cartridge ROM.
///
/// # Errors
/// Returns an error for missing marks, pointers or byte lists, or an invalid total length.
pub fn load(rom: Lorom<'_>) -> Result<Layout, ImportFault> {
    let read = |bank, address, len| {
        rom.read(RomAddress::new(bank, address), len)
            .map_err(ImportFault::Address)
    };
    let mark = |address| {
        let mut mark = [0; MARK_BYTES];
        mark.copy_from_slice(read(0x80, address, MARK_BYTES)?);
        Ok(CompletionMark(mark))
    };
    let completed = mark(0x82b9)?;
    let incomplete = mark(0x82ad)?;
    if completed == incomplete {
        return Err(ImportFault::CompletionMarks);
    }
    let counts = read(0x81, 0x8131, MAP_AREAS)?;
    let pointers = read(0x81, 0x82d6, MAP_AREAS * 2)?;
    let mut projection = std::array::from_fn(|_| Vec::new());
    for ((list, &count), &pointer) in projection
        .iter_mut()
        .zip(counts)
        .zip(pointers.as_chunks::<2>().0)
    {
        *list = read(0x81, u16::from_le_bytes(pointer), usize::from(count))?.to_vec();
    }
    if projection.iter().map(Vec::len).sum::<usize>() != PACKED_BYTES {
        return Err(ImportFault::ProjectionLength);
    }
    Ok(Layout {
        completed,
        incomplete,
        projection,
    })
}
