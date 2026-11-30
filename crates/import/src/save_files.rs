//! Import the cartridge's completion marks and packed map order.

use crate::reader::{Place, Reader, Refused, Why};
use crate::rom::Lorom;
use data::save_files::{CompletionMark, Layout, MAP_AREAS, MARK_BYTES, PACKED_BYTES};

/// Read format data from the cartridge ROM.
///
/// # Errors
/// Returns an error for missing marks, pointers or byte lists, or an invalid total length.
pub fn load(rom: Lorom<'_>) -> Result<Layout, Refused> {
    let read = Reader::new(rom, "save completion marks");
    let mark = |address| {
        read.array::<MARK_BYTES>(Place::new(0x80, address))
            .map(CompletionMark)
    };
    let completed = mark(0x82b9)?;
    let incomplete = mark(0x82ad)?;
    if completed == incomplete {
        return Err(read.refused(Why::Layout));
    }
    let read = read.record("packed map projection");
    let counts = read.bytes(Place::new(0x81, 0x8131), MAP_AREAS)?;
    let pointers = read.bytes(Place::new(0x81, 0x82d6), MAP_AREAS * 2)?;
    let mut projection = std::array::from_fn(|_| Vec::new());
    for ((list, &count), &pointer) in projection
        .iter_mut()
        .zip(counts)
        .zip(pointers.as_chunks::<2>().0)
    {
        *list = read
            .bytes(
                Place::new(0x81, u16::from_le_bytes(pointer)),
                usize::from(count),
            )?
            .to_vec();
    }
    if projection.iter().map(Vec::len).sum::<usize>() != PACKED_BYTES {
        return Err(read.refused(Why::Layout));
    }
    Ok(Layout {
        completed,
        incomplete,
        projection,
    })
}
