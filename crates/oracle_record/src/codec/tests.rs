use super::{
    ApuAccess, ApuAccessKind, Beam, CodecError, CpuRegisters, Cut, FrameRecord, Hit, Nmi, NmiKind,
    Pad, PpuRegisters, decode, encode,
};

fn with_byte(bytes: &[u8], at: usize, value: u8) -> Option<Vec<u8>> {
    let (head, tail) = bytes.split_at_checked(at)?;
    let (_, rest) = tail.split_first()?;
    Some([head, core::slice::from_ref(&value), rest].concat())
}

fn sample() -> FrameRecord {
    FrameRecord {
        index: 7,
        video_frame: 8539,
        pad: Pad(0x8010),
        cut: Cut::NmiReturn(Nmi {
            kind: NmiKind::Overrun,
            interrupted_pc: 0x85_846D,
            pad_poll: crate::PadPoll::Read,
        }),
        joypad_reads: 3,
        wait_entry: Some(Beam { v: 200, h: 1000 }),
        scan: crate::ScanHeight::Standard,
        cpu: CpuRegisters {
            a: 1,
            s: 0x1FF0,
            k: 0x85,
            mode: crate::CpuMode::Native,
            ..CpuRegisters::default()
        },
        wram: std::iter::repeat_n(0x55, 0x2_0000).collect(),
        vram: (0..0x8000u16).collect(),
        cgram: std::iter::repeat_n(0x7FFF, 0x100).collect(),
        oam: std::iter::repeat_n(1, 0x220).collect(),
        sram: std::iter::repeat_n(2, 0x2000).collect(),
        ppu: PpuRegisters {
            inidisp: 0x0F,
            m7: [-1, 2, -3, 4, -5, 6],
            bg_scroll: [[1, 2], [3, 4], [5, 6], [7, 0x3FF]],
            vtime: 31,
            dma: [[9; 11]; 8],
            ..PpuRegisters::default()
        },
        apu_log: Vec::from([ApuAccess {
            kind: ApuAccessKind::CpuWrite,
            port: 1,
            value: 0x2A,
        }]),
        hits: Vec::from([Hit {
            pc: 0x84_88F3,
            beam: Beam { v: 1, h: 2 },
            peek: [1, 2, 3, 4],
        }]),
    }
}

fn is_equal(a: &FrameRecord, b: &FrameRecord) -> bool {
    a.index == b.index
        && a.video_frame == b.video_frame
        && a.pad == b.pad
        && a.cut == b.cut
        && a.joypad_reads == b.joypad_reads
        && a.wait_entry == b.wait_entry
        && a.scan == b.scan
        && a.cpu == b.cpu
        && a.wram == b.wram
        && a.vram == b.vram
        && a.cgram == b.cgram
        && a.oam == b.oam
        && a.sram == b.sram
        && a.ppu == b.ppu
        && a.apu_log == b.apu_log
        && a.hits == b.hits
}

#[test]
fn a_record_decodes_to_itself() {
    let record = sample();
    let mut bytes = Vec::new();
    encode(&record, &mut bytes).expect("sample record encodes");
    assert!(is_equal(&decode(&bytes).expect("record decodes"), &record));
}

#[test]
fn short_and_long_bytes_are_refused() {
    let mut bytes = Vec::new();
    encode(&sample(), &mut bytes).expect("sample record encodes");
    let (_, short) = bytes.split_last().expect("encoded sample is nonempty");
    assert!(matches!(decode(short), Err(CodecError::Truncated(_))));
    bytes.push(0);
    assert_eq!(decode(&bytes).map(|_| ()), Err(CodecError::Trailing(1)));
    assert_eq!(decode(b"NOPE").map(|_| ()), Err(CodecError::BadMagic));
    let other_version = with_byte(&bytes, 4, 2).expect("version");
    assert_eq!(
        decode(&other_version).map(|_| ()),
        Err(CodecError::BadVersion(2))
    );
}

#[test]
fn named_frame_tags_and_apu_ports_are_checked() {
    let mut record = sample();
    record.hits.clear();
    let mut bytes = Vec::new();
    encode(&record, &mut bytes).expect("sample record encodes");
    let nmi_kind = 20;
    let pad_poll = 25;
    let scan = 35;
    let cpu = 51;
    let apu_kind = bytes.len() - 7;
    for (offset, field, encoded, candidates) in [
        (nmi_kind, "nmi kind", b'O', [0, 1, b'?']),
        (pad_poll, "pad poll", b'R', [0, 1, b'?']),
        (scan, "scan", b'S', [0, 1, b'?']),
        (cpu, "cpu mode", b'N', [0, 1, b'?']),
        (apu_kind, "apu kind", b'W', [0, 1, b'?']),
        (apu_kind + 1, "apu port", 1, [4, 5, b'?']),
    ] {
        assert_eq!(bytes[offset], encoded, "{field}");
        for tag in candidates {
            let malformed = with_byte(&bytes, offset, tag).expect(field);
            assert_eq!(
                decode(&malformed).map(|_| ()),
                Err(CodecError::BadTag { field, tag }),
            );
        }
    }
}
