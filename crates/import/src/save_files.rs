use crate::reader::{Reader, Refused, RomAddress, Why};
use crate::rom::Lorom;
use ::save_files::{CompletionMark, MARK_BYTES};
use data::save_files::{Layout, MAP_AREAS, PACKED_BYTES};

pub fn load(rom: Lorom<'_>) -> Result<Layout, Refused> {
    let read = Reader::new(rom, "save completion marks");
    let mark = |address| {
        read.array::<MARK_BYTES>(RomAddress::new(0x80, address))
            .map(CompletionMark)
    };
    let completed = mark(0x82b9)?;
    let incomplete = mark(0x82ad)?;
    if completed == incomplete {
        Err(read.refused(Why::Layout))
    } else {
        let packed = read.record("packed map projection");
        let counts = packed.array::<MAP_AREAS>(RomAddress::new(0x81, 0x8131))?;
        let pointers = packed.word_array::<MAP_AREAS>(RomAddress::new(0x81, 0x82d6))?;
        let projection: [Vec<u8>; MAP_AREAS] = counts
            .into_iter()
            .zip(pointers)
            .map(|(count, pointer)| packed.bytes(RomAddress::new(0x81, pointer), count.into()))
            .map(|list| list.map(Vec::from))
            .collect::<Result<Vec<Vec<u8>>, Refused>>()?
            .try_into()
            .map_err(|_| packed.refused(Why::Layout))?;
        if projection.iter().map(Vec::len).sum::<usize>() == PACKED_BYTES {
            Ok(Layout {
                completed,
                incomplete,
                projection,
            })
        } else {
            Err(packed.refused(Why::Layout))
        }
    }
}
