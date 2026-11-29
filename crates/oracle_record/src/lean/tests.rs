use super::*;
use crate::{CpuRegisters, Cut, Pad, PpuRegisters};

/// Record `index`, whose WRAM byte $1234 and VRAM word $4000 hold `change`.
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
        index,
        video_frame: 100,
        pad: Pad(0x8010),
        cut: Cut::VblankWithoutNmi,
        joypad_reads: 1,
        wait_entry: None,
        overscan: false,
        cpu: CpuRegisters::default(),
        wram: wram.into_boxed_slice(),
        vram,
        cgram: vec![0x7FFF; 0x100].into_boxed_slice(),
        oam: vec![1; 0x220].into_boxed_slice(),
        sram: vec![2; 0x2000].into_boxed_slice(),
        ppu: PpuRegisters::default(),
        apu_log: Vec::new(),
        hits: Vec::new(),
    }
}

fn same(a: &FrameRecord, b: &FrameRecord) -> bool {
    (a.index, a.cut, a.pad, a.cpu, a.ppu) == (b.index, b.cut, b.pad, b.cpu, b.ppu)
        && (&a.wram, &a.vram, &a.cgram, &a.oam, &a.sram)
            == (&b.wram, &b.vram, &b.cgram, &b.oam, &b.sram)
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
                position.is_multiple_of(KEY_INTERVAL),
                &mut bytes,
            );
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
        assert_eq!(decoded.map(|decoded| same(&decoded, record)), Ok(true));
    }
    let whole = encoded.first().map_or(0, Vec::len);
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
    let changes = encoded.get(1).map(Vec::as_slice).unwrap_or_default();
    assert_eq!(
        decode(changes, &mut memories).map(|_| ()),
        Err(CodecError::NoBase)
    );
}

#[test]
fn short_and_long_bytes_are_refused() {
    let encoded = chain(&[record(0, 0)]);
    let mut bytes = encoded.into_iter().next().unwrap_or_default();
    let short = bytes
        .get(..bytes.len().saturating_sub(1))
        .unwrap_or_default();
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
