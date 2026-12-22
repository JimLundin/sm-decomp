use crate::reader::{Place, Reader, Refused, Why};
use crate::rom::Lorom;
use ::save_files::{CompletionMark, MARK_BYTES};
use data::save_files::{Layout, MAP_AREAS, PACKED_BYTES};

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
    let counts = read.array::<MAP_AREAS>(Place::new(0x81, 0x8131))?;
    let pointers = read.word_array::<MAP_AREAS>(Place::new(0x81, 0x82d6))?;
    let mut projection = std::array::from_fn(|_| Vec::new());
    for ((list, count), pointer) in projection.iter_mut().zip(counts).zip(pointers) {
        *list = read
            .bytes(Place::new(0x81, pointer), usize::from(count))?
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
