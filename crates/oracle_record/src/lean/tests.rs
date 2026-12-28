use super::{CodecError, FrameRecord, Memories, MemoryRecord, decode, encode};
use crate::{CpuRegisters, Cut, Pad, PpuRegisters};

fn record(index: u64, change: u8) -> FrameRecord {
    let wram = (0..0x2_0000)
        .map(|offset| if offset == 0x1234 { change } else { 0x55 })
        .collect();
    let vram = (0..0x4000u16)
        .chain([u16::from(change)])
        .chain(0x4001..0x8000)
        .collect();
    FrameRecord {
        video_frame: 100,
        pad: Pad(0x8010),
        joypad_reads: 1,
        ..FrameRecord::fixture(index, wram, vram, 0x2000)
    }
}

#[derive(Debug, PartialEq)]
struct Lean {
    index: u64,
    cut: Cut,
    pad: Pad,
    cpu: CpuRegisters,
    ppu: PpuRegisters,
    wram: Vec<u8>,
    vram: Vec<u16>,
    cgram: Vec<u16>,
    oam: Vec<u8>,
    sram: Vec<u8>,
}

fn lean(record: &FrameRecord) -> Lean {
    Lean {
        index: record.index,
        cut: record.cut,
        pad: record.pad,
        cpu: record.cpu,
        ppu: record.ppu,
        wram: record.wram.to_vec(),
        vram: record.vram.to_vec(),
        cgram: record.cgram.to_vec(),
        oam: record.oam.to_vec(),
        sram: record.sram.to_vec(),
    }
}

fn chain(records: &[FrameRecord]) -> Vec<Vec<u8>> {
    let mut memories = Memories::default();
    records
        .iter()
        .enumerate()
        .map(|(position, record)| {
            let mut bytes = Vec::new();
            encode(
                record,
                &mut memories,
                MemoryRecord::at(u64::try_from(position).unwrap()),
                &mut bytes,
            )
            .expect("sample record encodes");
            bytes
        })
        .collect()
}

#[test]
fn a_chain_decodes_to_its_records() {
    let records = [record(0, 0), record(1, 9), record(2, 9), record(3, 0xA0)];
    let encoded = chain(&records);
    let mut memories = Memories::default();
    for (bytes, record) in encoded.iter().zip(&records) {
        let decoded = decode(bytes, &mut memories);
        assert_eq!(lean(&decoded.expect("record decodes")), lean(record));
    }
    let whole = match encoded.first() {
        Some(bytes) => bytes.len(),
        None => 0,
    };
    assert_eq!(
        encoded
            .iter()
            .skip(1)
            .position(|bytes| bytes.len() * 100 >= whole),
        None
    );
}

#[test]
fn changes_without_the_record_before_are_refused() {
    let encoded = chain(&[record(0, 0), record(1, 9)]);
    let mut memories = Memories::default();
    let changes = encoded.get(1).expect("encoded changes record");
    assert_eq!(
        decode(changes, &mut memories).map(|_| ()),
        Err(CodecError::NoBase)
    );
}

#[test]
fn short_and_long_bytes_are_refused() {
    let encoded = chain(&[record(0, 0)]);
    let mut bytes = encoded.into_iter().next().expect("encoded sample");
    let (_, short) = bytes.split_last().expect("encoded sample is nonempty");
    assert_eq!(
        decode(short, &mut Memories::default()).map(|_| ()),
        Err(CodecError::Truncated("memories"))
    );
    bytes.push(0);
    assert_eq!(
        decode(&bytes, &mut Memories::default()).map(|_| ()),
        Err(CodecError::Trailing(1))
    );
}

#[test]
fn retired_versions_and_unknown_memory_tags_are_refused() {
    const LEAN_VERSION: usize = 4;
    const KIND: usize = 5;
    const FRAME_VERSION: usize = 14;
    let encoded = chain(&[record(0, 0), record(1, 9)]);
    let [whole, delta] = encoded.first_chunk().expect("whole and delta records");
    assert_eq!(whole.first_chunk(), Some(b"SMFL\x02W"));
    assert_eq!(delta.first_chunk(), Some(b"SMFL\x02D"));
    let (_, body) = whole
        .split_first_chunk::<10>()
        .expect("header and body length");
    assert_eq!(body.first_chunk(), Some(b"SMFR\x03"));
    let retired = crate::with_byte(whole, LEAN_VERSION, 1).expect("lean version");
    assert_eq!(
        decode(&retired, &mut Memories::default()).map(|_| ()),
        Err(CodecError::BadVersion(1))
    );
    let old_record = crate::with_byte(whole, FRAME_VERSION, 2).expect("frame version");
    assert_eq!(
        decode(&old_record, &mut Memories::default()).map(|_| ()),
        Err(CodecError::BadVersion(2))
    );
    for tag in [0, 1, b'?'] {
        let unknown = crate::with_byte(whole, KIND, tag).expect("memory kind");
        assert_eq!(
            decode(&unknown, &mut Memories::default()).map(|_| ()),
            Err(CodecError::BadTag { field: "kind", tag })
        );
    }
}
