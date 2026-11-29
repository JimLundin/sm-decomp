use super::*;

fn sample() -> FrameRecord {
    FrameRecord {
        index: 7,
        video_frame: 8539,
        pad: Pad(0x8010),
        cut: Cut::NmiReturn(Nmi {
            kind: NmiKind::Overrun,
            interrupted_pc: 0x85_846D,
            polled: true,
        }),
        joypad_reads: 3,
        wait_entry: Some(Beam { v: 200, h: 1000 }),
        overscan: false,
        cpu: CpuRegisters {
            a: 1,
            s: 0x1FF0,
            k: 0x85,
            emulation: false,
            ..CpuRegisters::default()
        },
        wram: vec![0x55; 0x2_0000].into_boxed_slice(),
        vram: (0..0x8000u16).collect(),
        cgram: vec![0x7FFF; 0x100].into_boxed_slice(),
        oam: vec![1; 0x220].into_boxed_slice(),
        sram: vec![2; 0x2000].into_boxed_slice(),
        ppu: PpuRegisters {
            inidisp: 0x0F,
            m7: [-1, 2, -3, 4, -5, 6],
            bg_scroll: [[1, 2], [3, 4], [5, 6], [7, 0x3FF]],
            vtime: 31,
            dma: [[9; 11]; 8],
            ..PpuRegisters::default()
        },
        apu_log: vec![ApuAccess {
            kind: ApuAccessKind::CpuWrite,
            port: 1,
            value: 0x2A,
        }],
        hits: vec![Hit {
            pc: 0x84_88F3,
            beam: Beam { v: 1, h: 2 },
            peek: [1, 2, 3, 4],
        }],
    }
}

fn same(a: &FrameRecord, b: &FrameRecord) -> bool {
    (
        a.index,
        a.video_frame,
        a.pad,
        a.cut,
        a.joypad_reads,
        a.wait_entry,
    ) == (
        b.index,
        b.video_frame,
        b.pad,
        b.cut,
        b.joypad_reads,
        b.wait_entry,
    ) && (
        a.overscan, a.cpu, &a.wram, &a.vram, &a.cgram, &a.oam, &a.sram,
    ) == (
        b.overscan, b.cpu, &b.wram, &b.vram, &b.cgram, &b.oam, &b.sram,
    ) && (a.ppu, &a.apu_log, &a.hits) == (b.ppu, &b.apu_log, &b.hits)
}

#[test]
fn a_record_decodes_to_itself() {
    let record = sample();
    let mut bytes = Vec::new();
    encode(&record, &mut bytes);
    assert_eq!(
        decode(&bytes).map(|decoded| same(&decoded, &record)),
        Ok(true)
    );
}

#[test]
fn short_and_long_bytes_are_refused() {
    let mut bytes = Vec::new();
    encode(&sample(), &mut bytes);
    let short = bytes
        .get(..bytes.len().saturating_sub(1))
        .unwrap_or_default();
    assert!(matches!(decode(short), Err(CodecError::Truncated(_))));
    bytes.push(0);
    assert_eq!(decode(&bytes).map(|_| ()), Err(CodecError::Trailing(1)));
    assert_eq!(decode(b"NOPE").map(|_| ()), Err(CodecError::BadMagic));
}
