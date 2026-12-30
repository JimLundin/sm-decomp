use super::{
    ApuAccess, ApuAccessKind, Beam, CodecError, CpuRegisters, Cut, FrameRecord, Hit, Nmi, NmiKind,
    Pad, PpuRegisters, WireField, decode, encode,
};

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
        cpu: sample_cpu(),
        wram: std::iter::repeat_n(0x55, 0x2_0000).collect(),
        vram: (0..0x8000u16).collect(),
        cgram: std::iter::repeat_n(0x7FFF, 0x100).collect(),
        oam: std::iter::repeat_n(1, 0x220).collect(),
        sram: std::iter::repeat_n(2, 0x2000).collect(),
        ppu: sample_ppu(),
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

fn sample_cpu() -> CpuRegisters {
    CpuRegisters {
        a: 1,
        s: 0x1FF0,
        k: 0x85,
        mode: crate::CpuMode::Native,
        ..CpuRegisters::ZERO
    }
}

const SAMPLE_CHANNEL: [u8; 11] = [9; 11];

fn sample_ppu() -> PpuRegisters {
    PpuRegisters {
        inidisp: 0x0F,
        m7: [-1, 2, -3, 4, -5, 6],
        bg_scroll: [[1, 2], [3, 4], [5, 6], [7, 0x3FF]],
        vtime: 31,
        dma: [SAMPLE_CHANNEL; 8],
        ..PpuRegisters::default()
    }
}

fn encoded(record: &FrameRecord) -> Vec<u8> {
    let mut bytes = Vec::new();
    encode(record, &mut bytes).expect("sample record encodes");
    bytes
}

#[test]
fn a_record_decodes_to_itself() {
    let record = sample();
    let bytes = encoded(&record);
    assert_eq!(decode(&bytes).expect("record decodes"), record);
}

#[test]
fn short_and_long_bytes_are_refused() {
    let mut bytes = encoded(&sample());
    let (_, short) = bytes.split_last().expect("encoded sample is nonempty");
    assert_eq!(
        decode(short).err(),
        Some(CodecError::Truncated(WireField::HitPeek))
    );
    bytes.push(0);
    assert_eq!(decode(&bytes).map(|_| ()), Err(CodecError::Trailing(1)));
    assert_eq!(decode(b"NOPE").map(|_| ()), Err(CodecError::BadMagic));
    let other_version = crate::with_byte(&bytes, 4, 2).expect("version");
    assert_eq!(
        decode(&other_version).map(|_| ()),
        Err(CodecError::BadVersion(2))
    );
}

#[test]
fn named_frame_tags_and_apu_ports_are_checked() {
    let mut record = sample();
    record.hits.clear();
    let bytes = encoded(&record);
    let nmi_kind = 20;
    let pad_poll = 25;
    let scan = 35;
    let cpu = 51;
    let apu_kind = bytes.len() - 7;
    for (offset, field, encoded, candidates) in [
        (nmi_kind, WireField::NmiKind, b'O', [0, 1, b'?']),
        (pad_poll, WireField::PadPoll, b'R', [0, 1, b'?']),
        (scan, WireField::Scan, b'S', [0, 1, b'?']),
        (cpu, WireField::CpuMode, b'N', [0, 1, b'?']),
        (apu_kind, WireField::ApuKind, b'W', [0, 1, b'?']),
        (apu_kind + 1, WireField::ApuPort, 1, [4, 5, b'?']),
    ] {
        let name = field.to_string();
        assert_eq!(bytes.get(offset), Some(&encoded), "{name}");
        for tag in candidates {
            let malformed = crate::with_byte(&bytes, offset, tag).expect(&name);
            assert_eq!(
                decode(&malformed).map(|_| ()),
                Err(CodecError::BadTag { field, tag }),
            );
        }
    }
}
