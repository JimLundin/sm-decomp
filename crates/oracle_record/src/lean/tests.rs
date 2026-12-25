use super::{CodecError, FrameRecord, Memories, MemoryRecord, decode, encode};
use crate::Pad;

fn record(index: u64, change: u8) -> FrameRecord {
    let mut wram = vec![0x55; 0x2_0000];
    if let Some(byte) = wram.get_mut(0x1234) {
        *byte = change;
    }
    let mut vram: Box<[u16]> = (0..0x8000u16).collect();
    if let Some(word) = vram.get_mut(0x4000) {
        *word = u16::from(change);
    }
    FrameRecord {
        video_frame: 100,
        pad: Pad(0x8010),
        joypad_reads: 1,
        ..FrameRecord::fixture(index, wram, vram, 0x2000)
    }
}

fn is_same_lean(a: &FrameRecord, b: &FrameRecord) -> bool {
    a.index == b.index
        && a.cut == b.cut
        && a.pad == b.pad
        && a.cpu == b.cpu
        && a.ppu == b.ppu
        && a.wram == b.wram
        && a.vram == b.vram
        && a.cgram == b.cgram
        && a.oam == b.oam
        && a.sram == b.sram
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
        assert!(is_same_lean(&decoded.expect("record decodes"), record));
    }
    let whole = match encoded.first() {
        Some(bytes) => bytes.len(),
        None => 0,
    };
    assert!(
        encoded
            .iter()
            .skip(1)
            .all(|bytes| bytes.len() * 100 < whole)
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
    assert!(matches!(
        decode(short, &mut Memories::default()),
        Err(CodecError::Truncated(_))
    ));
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
    let mut retired = whole.clone();
    *retired.get_mut(LEAN_VERSION).expect("lean version") = 1;
    assert_eq!(
        decode(&retired, &mut Memories::default()).map(|_| ()),
        Err(CodecError::BadVersion(1))
    );
    let mut old_record = whole.clone();
    *old_record.get_mut(FRAME_VERSION).expect("frame version") = 2;
    assert_eq!(
        decode(&old_record, &mut Memories::default()).map(|_| ()),
        Err(CodecError::BadVersion(2))
    );
    for tag in [0, 1, b'?'] {
        let mut unknown = whole.clone();
        *unknown.get_mut(KIND).expect("memory kind") = tag;
        assert_eq!(
            decode(&unknown, &mut Memories::default()).map(|_| ()),
            Err(CodecError::BadTag { field: "kind", tag })
        );
    }
}
