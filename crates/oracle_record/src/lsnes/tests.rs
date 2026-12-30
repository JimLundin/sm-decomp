use super::{
    Beam, Capture, CpuRegisters, Cut, FrameRecord, HEADER, MAGIC, MEMORIES, PPU_BYTES, Pad,
    PpuRegisters, RawError, STREAMS_MAGIC, Streams, blank, decode, decode_selected, read,
};
use crate::codec::WireField;

fn header() -> [u8; HEADER] {
    capture_header(0, b'R')
}

fn capture_header(frame: u32, payload: u8) -> [u8; HEADER] {
    let cut_prefix = [1, 0, 0, 0, 0, b'S'];
    let timing = [0, 0, 0, 0, b'N', 0, 0, 0, 0, b'S'];
    let pad = [0; 2];
    let cpu_registers = [0; 15];
    [
        b"OHR2".as_slice(),
        &cut_prefix,
        &timing,
        &frame.to_le_bytes(),
        &pad,
        &cpu_registers,
        &[b'N', payload],
    ]
    .concat()
    .try_into()
    .expect("capture header width")
}

fn streams(tag: u8, tail: &[u8]) -> Vec<u8> {
    let header = header();
    let ppu_padding = [0; PPU_BYTES - 1];
    [
        header.as_slice(),
        b"OHS2",
        &[tag],
        &[10],
        &ppu_padding,
        tail,
    ]
    .concat()
}

#[test]
fn selected_capture_must_match_before_the_record_changes() {
    let mut full = [capture_header(0, b'F').as_slice(), &[0x10]].concat();
    full.resize(HEADER + MEMORIES, 0);
    let registers = capture_header(1, b'R');
    let mut record = blank();
    record.wram.get_mut(..1).expect("a WRAM byte").fill(0x20);
    assert_eq!(
        decode_selected(&full, &mut record, Capture::Registers, None),
        Err(RawError::CaptureMismatch {
            expected: Capture::Registers,
            actual: Capture::Full,
        }),
    );
    assert_eq!(
        decode_selected(&registers, &mut record, Capture::Full, None),
        Err(RawError::CaptureMismatch {
            expected: Capture::Full,
            actual: Capture::Registers,
        }),
    );
    assert_eq!(record.wram.first(), Some(&0x20));
    assert_eq!(record.video_frame, 0);

    decode_selected(&full, &mut record, Capture::Full, None).unwrap();
    decode_selected(&registers, &mut record, Capture::Registers, None).unwrap();
    assert_eq!(record.wram.first(), Some(&0x10));
    assert_eq!(record.video_frame, 1);
}

struct StreamPacket {
    selection: Option<Streams>,
    packet: Vec<u8>,
}

#[test]
fn selected_streams_use_the_tags_even_when_observations_are_empty() {
    let packets = [
        StreamPacket {
            selection: None,
            packet: header().to_vec(),
        },
        StreamPacket {
            selection: Some(Streams::Ppu),
            packet: streams(b'P', &[]),
        },
        StreamPacket {
            selection: Some(Streams::PpuWithApu),
            packet: streams(b'A', &[0; 4]),
        },
    ];
    for sample in &packets {
        check_stream_choices(&packets, sample);
    }
}

fn check_stream_choices(packets: &[StreamPacket], sample: &StreamPacket) {
    let actual = sample.selection;
    let packet = sample.packet.as_slice();
    let mut record = blank();
    let mismatches = packets
        .iter()
        .map(|choice| choice.selection)
        .filter(|&expected| expected != actual);
    for expected in mismatches {
        record = FrameRecord {
            ppu: PpuRegisters {
                inidisp: 0x55,
                ..record.ppu
            },
            ..record
        };
        let result = decode_selected(packet, &mut record, Capture::Registers, expected);
        assert_eq!(result, Err(RawError::StreamsMismatch { expected, actual }));
        assert_eq!(record.ppu.inidisp, 0x55);
    }
    decode_selected(packet, &mut record, Capture::Registers, actual).unwrap();
    assert_eq!(record.apu_log, Vec::new());
}

#[test]
fn legacy_headers_and_tags_are_refused() {
    let mut bytes = [0; HEADER];
    bytes
        .get_mut(..4)
        .expect("a magic")
        .copy_from_slice(b"OHR1");
    assert_eq!(
        decode(&bytes, &mut blank()),
        Err(RawError::NoHeader(HEADER))
    );

    let valid = header();
    assert_eq!(decode(&valid, &mut blank()).err(), None);
    assert_eq!(read(&valid).err(), Some(RawError::ShortOfMemories(HEADER)));
    for (offset, field) in [
        (9, WireField::PadPoll),
        (14, WireField::WaitEntryRaw),
        (19, WireField::Scan),
        (41, WireField::CpuMode),
        (42, WireField::Payload),
    ] {
        let name = field.to_string();
        let malformed = crate::with_byte(&valid, offset, 1).expect(&name);
        assert_eq!(
            decode(&malformed, &mut blank()),
            Err(RawError::Tag { field, tag: 1 }),
        );
    }

    let unknown_cut = crate::with_byte(&valid, 4, 3).expect("cut kind");
    assert_eq!(decode(&unknown_cut, &mut blank()), Err(RawError::Kind(3)));

    let old_streams: Vec<u8> = [valid.as_slice(), b"OHS1\x04"].concat();
    assert_eq!(
        decode(&old_streams, &mut blank()),
        Err(RawError::NoStreamsHeader)
    );
}

struct ApuSample {
    kind: u8,
    port: u8,
    value: u8,
}

impl ApuSample {
    const fn into_tail(self) -> [u8; 7] {
        [1, 0, 0, 0, self.kind, self.port, self.value]
    }
}

struct RejectedApuSample {
    sample: ApuSample,
    expected: RawError,
}

#[test]
fn optional_streams_are_exact_and_bare_records_clear_observations() {
    let mut record = blank();
    let ppu = streams(b'P', &[]);
    decode(&ppu, &mut record).unwrap();
    assert_eq!(record.ppu.inidisp, 10);
    for tag in [0, 2, 4, b'?'] {
        assert_eq!(
            decode(&streams(tag, &[]), &mut record),
            Err(RawError::UnknownStreams(tag))
        );
    }
    let apu = check_apu_capture(&mut record);
    decode(&header(), &mut record).unwrap();
    assert_eq!(record.ppu, PpuRegisters::default());
    assert_eq!(record.apu_log, Vec::new());

    check_trailing_streams(&mut record);
    let (_, cut_registers) = ppu.split_last().expect("a PPU stream");
    let (_, cut_log) = apu.split_last().expect("an APU stream");
    for (bytes, length) in [(cut_registers, 150), (cut_log, 157)] {
        assert_eq!(
            decode(bytes, &mut record),
            Err(RawError::StreamsCutShort(length))
        );
    }
    for RejectedApuSample { sample, expected } in REJECTED_APU_SAMPLES {
        let bytes = streams(b'A', &sample.into_tail());
        assert_eq!(decode(&bytes, &mut record), Err(expected));
    }
}

fn check_apu_capture(record: &mut FrameRecord) -> Vec<u8> {
    let captured = ApuSample {
        kind: b'R',
        port: 3,
        value: 0x42,
    }
    .into_tail();
    let apu = streams(b'A', &captured);
    decode(&apu, record).unwrap();
    assert_eq!(record.apu_log.first().map(|access| access.port), Some(3));
    let refused = ApuSample {
        kind: b'W',
        port: 4,
        value: 0,
    }
    .into_tail();
    let invalid = crate::with_byte(&streams(b'A', &refused), 20, 8).expect("apu kind");
    assert_ne!(decode(&invalid, record).err(), None);
    assert_eq!(record.video_frame, 0);
    assert_eq!(record.apu_log.first().map(|access| access.port), Some(3));
    apu
}

fn check_trailing_streams(record: &mut FrameRecord) {
    for bytes in [streams(b'P', &[0]), streams(b'A', &[0, 0, 0, 0, 0])] {
        assert_eq!(decode(&bytes, record), Err(RawError::TrailingStreams(1)));
    }
}

const REJECTED_APU_SAMPLES: [RejectedApuSample; 4] = [
    RejectedApuSample {
        sample: ApuSample {
            kind: 0,
            port: 0,
            value: 0x42,
        },
        expected: RawError::Tag {
            field: WireField::ApuKind,
            tag: 0,
        },
    },
    RejectedApuSample {
        sample: ApuSample {
            kind: 1,
            port: 0,
            value: 0x42,
        },
        expected: RawError::Tag {
            field: WireField::ApuKind,
            tag: 1,
        },
    },
    RejectedApuSample {
        sample: ApuSample {
            kind: b'?',
            port: 0,
            value: 0x42,
        },
        expected: RawError::Tag {
            field: WireField::ApuKind,
            tag: b'?',
        },
    },
    RejectedApuSample {
        sample: ApuSample {
            kind: b'W',
            port: 4,
            value: 0x42,
        },
        expected: RawError::Tag {
            field: WireField::ApuPort,
            tag: 4,
        },
    },
];

fn register_packet() -> Vec<u8> {
    [
        MAGIC.as_slice(),
        &[2],
        &0x1234_5678_u32.to_le_bytes(),
        b"S",
        &0x4567_89AB_u32.to_le_bytes(),
        b"W",
        &[1, 2, 3, 4],
        b"S",
        &0xABCD_EF12_u32.to_le_bytes(),
        &[5, 6],
        &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
        b"ER",
    ]
    .concat()
}

#[test]
fn register_order() {
    let mut record = blank();
    decode(&register_packet(), &mut record).unwrap();
    assert_eq!(
        record.cut,
        Cut::NmiStillRunning {
            interrupted_pc: 0x1234_5678
        }
    );
    assert_eq!(record.joypad_reads, 0x4567_89AB);
    assert_eq!(
        record.wait_entry,
        Some(Beam {
            v: 0x0201,
            h: 0x0403
        })
    );
    assert_eq!(record.video_frame, 0xABCD_EF12);
    assert_eq!(record.pad, Pad(0x0605));
    assert_eq!(
        record.cpu,
        CpuRegisters {
            a: 0x0201,
            x: 0x0403,
            y: 0x0605,
            s: 0x0807,
            pc: 0x0A09,
            d: 0x0C0B,
            k: 13,
            db: 14,
            p: 15,
            mode: crate::CpuMode::Emulation,
        }
    );
}

#[test]
fn captured_dma_offset() {
    let packet = [
        header().as_slice(),
        STREAMS_MAGIC,
        b"P",
        &[0; 57],
        &[19],
        &[23; 88],
    ]
    .concat();
    let mut record = blank();
    decode(&packet, &mut record).unwrap();
    assert_eq!(
        record.ppu,
        PpuRegisters {
            setini: 19,
            dma: [[23; 11]; 8],
            ..PpuRegisters::default()
        }
    );
}
