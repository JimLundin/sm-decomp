use crate::{
    ApuAccess, ApuAccessKind, Beam, CpuMode, CpuRegisters, Cut, FrameRecord, Nmi, NmiKind, Pad,
    PadPoll, PpuRegisters, ScanHeight,
};
use core::fmt;

const MAGIC: &[u8; 4] = b"OHR2";
const HEADER: usize = 43;
const WRAM: usize = 0x2_0000;
const VRAM: usize = 0x1_0000;
const CGRAM: usize = 0x200;
const OAM: usize = 0x220;
const SRAM: usize = 0x2000;
const MEMORIES: usize = WRAM + VRAM + CGRAM + OAM + SRAM;
const STREAMS_MAGIC: &[u8; 4] = b"OHS2";
const PPU_BYTES: usize = 58 + 88;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Capture {
    Registers,
    #[default]
    Full,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Streams {
    Ppu,
    PpuAndApuLog,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RawError {
    NoHeader(usize),
    ShortOfMemories(usize),
    Kind(u8),
    NoStreamsHeader,
    StreamsCutShort(usize),
    UnknownStreams(u8),
    TrailingStreams(usize),
    Tag {
        field: &'static str,
        tag: u8,
    },
    CaptureMismatch {
        expected: Capture,
        actual: Capture,
    },
    StreamsMismatch {
        expected: Option<Streams>,
        actual: Option<Streams>,
    },
}

impl fmt::Display for RawError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoHeader(length) => write!(f, "no header in {length} bytes"),
            Self::ShortOfMemories(length) => write!(f, "{length} bytes, short of the memories"),
            Self::Kind(kind) => write!(f, "kind {kind}"),
            Self::NoStreamsHeader => write!(f, "no streams header"),
            Self::StreamsCutShort(length) => write!(f, "streams cut short at {length} bytes"),
            Self::UnknownStreams(tag) => write!(f, "unknown stream tag {tag:#04x}"),
            Self::TrailingStreams(length) => write!(f, "{length} bytes after the streams"),
            Self::Tag { field, tag } => write!(f, "{field}: tag {tag}"),
            Self::CaptureMismatch { expected, actual } => {
                write!(f, "expected {expected:?} capture, got {actual:?}")
            }
            Self::StreamsMismatch { expected, actual } => {
                write!(f, "expected streams {expected:?}, got {actual:?}")
            }
        }
    }
}

#[must_use]
pub fn blank() -> FrameRecord {
    FrameRecord {
        index: 0,
        video_frame: 0,
        pad: Pad(0),
        cut: Cut::VblankWithoutNmi,
        joypad_reads: 0,
        wait_entry: None,
        scan: ScanHeight::Standard,
        cpu: CpuRegisters::default(),
        wram: vec![0; WRAM].into_boxed_slice(),
        vram: vec![0; VRAM / 2].into_boxed_slice(),
        cgram: vec![0; CGRAM / 2].into_boxed_slice(),
        oam: vec![0; OAM].into_boxed_slice(),
        sram: vec![0; SRAM].into_boxed_slice(),
        ppu: PpuRegisters::default(),
        apu_log: Vec::new(),
        hits: Vec::new(),
    }
}

fn le16(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([bytes[at], bytes[at + 1]])
}

fn le32(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

fn decode_ppu(bytes: &[u8]) -> PpuRegisters {
    let mut at = 0;
    let mut byte = || {
        let value = bytes[at];
        at += 1;
        value
    };
    let mut ppu = PpuRegisters {
        inidisp: byte(),
        obsel: byte(),
        bgmode: byte(),
        mosaic: byte(),
        ..PpuRegisters::default()
    };
    ppu.bg_sc = [byte(), byte(), byte(), byte()];
    ppu.bg12nba = byte();
    ppu.bg34nba = byte();
    for layer in &mut ppu.bg_scroll {
        for value in layer.iter_mut() {
            *value = u16::from_le_bytes([byte(), byte()]);
        }
    }
    ppu.m7sel = byte();
    for value in &mut ppu.m7 {
        *value = i16::from_le_bytes([byte(), byte()]);
    }
    ppu.window_select = [byte(), byte(), byte()];
    ppu.window_positions = [byte(), byte(), byte(), byte()];
    ppu.wbglog = byte();
    ppu.wobjlog = byte();
    ppu.screens = [byte(), byte(), byte(), byte()];
    ppu.cgwsel = byte();
    ppu.cgadsub = byte();
    ppu.fixed_color = [byte(), byte(), byte()];
    ppu.setini = byte();
    for channel in &mut ppu.dma {
        for value in channel.iter_mut() {
            *value = byte();
        }
    }
    ppu
}

#[derive(Clone, Copy)]
enum Expected {
    Any,
    Full,
    Selected {
        capture: Capture,
        streams: Option<Streams>,
    },
}

impl Expected {
    fn capture(self, actual: Capture, length: usize) -> Result<(), RawError> {
        match self {
            Self::Full if actual != Capture::Full => Err(RawError::ShortOfMemories(length)),
            Self::Selected {
                capture: expected, ..
            } if actual != expected => Err(RawError::CaptureMismatch { expected, actual }),
            _ => Ok(()),
        }
    }

    fn streams(self, actual: Option<Streams>) -> Result<(), RawError> {
        match self {
            Self::Selected {
                streams: expected, ..
            } if actual != expected => Err(RawError::StreamsMismatch { expected, actual }),
            _ => Ok(()),
        }
    }
}

pub fn decode(bytes: &[u8], record: &mut FrameRecord) -> Result<(), RawError> {
    decode_packet(bytes, record, Expected::Any).map(|_| ())
}

pub fn decode_selected(
    bytes: &[u8],
    record: &mut FrameRecord,
    capture: Capture,
    streams: Option<Streams>,
) -> Result<(), RawError> {
    decode_packet(bytes, record, Expected::Selected { capture, streams }).map(|_| ())
}

fn decode_packet(
    bytes: &[u8],
    record: &mut FrameRecord,
    expected: Expected,
) -> Result<Option<Streams>, RawError> {
    if bytes.len() < HEADER || !bytes.starts_with(MAGIC) {
        return Err(RawError::NoHeader(bytes.len()));
    }
    let capture = match bytes[42] {
        b'F' if bytes.len() >= HEADER + MEMORIES => Capture::Full,
        b'F' => return Err(RawError::ShortOfMemories(bytes.len())),
        b'R' => Capture::Registers,
        tag => {
            return Err(RawError::Tag {
                field: "payload",
                tag,
            });
        }
    };
    expected.capture(capture, bytes.len())?;
    let pad_poll = raw_tag("pad poll", bytes[9], &PadPoll::TAGS)?;
    let interrupted_pc = le32(bytes, 5);
    let cut = match bytes[4] {
        0 => Cut::NmiReturn(Nmi {
            kind: if crate::game::is_wait_site(interrupted_pc) {
                NmiKind::Requested
            } else {
                NmiKind::Overrun
            },
            interrupted_pc,
            pad_poll,
        }),
        1 => Cut::VblankWithoutNmi,
        2 => Cut::NmiStillRunning { interrupted_pc },
        other => return Err(RawError::Kind(other)),
    };
    let wait_entry = match bytes[14] {
        b'N' => None,
        b'W' => Some(Beam {
            v: le16(bytes, 15),
            h: le16(bytes, 17),
        }),
        tag => {
            return Err(RawError::Tag {
                field: "wait entry",
                tag,
            });
        }
    };
    let scan = raw_tag("scan", bytes[19], &ScanHeight::TAGS)?;
    let cpu = CpuRegisters {
        a: le16(bytes, 26),
        x: le16(bytes, 28),
        y: le16(bytes, 30),
        s: le16(bytes, 32),
        pc: le16(bytes, 34),
        d: le16(bytes, 36),
        k: bytes[38],
        db: bytes[39],
        p: bytes[40],
        mode: raw_tag("cpu mode", bytes[41], &CpuMode::TAGS)?,
    };
    let end = match capture {
        Capture::Registers => HEADER,
        Capture::Full => HEADER + MEMORIES,
    };
    let streams = decode_streams(&bytes[end..])?;
    expected.streams(streams.selection)?;
    record.cut = cut;
    record.joypad_reads = le32(bytes, 10);
    record.wait_entry = wait_entry;
    record.scan = scan;
    record.video_frame = le32(bytes, 20);
    record.pad = Pad(le16(bytes, 24));
    record.cpu = cpu;
    record.ppu = streams.ppu;
    record.apu_log = streams.apu_log;
    if matches!(capture, Capture::Full) {
        let mut at = HEADER;
        let mut take = |size: usize| {
            let part = &bytes[at..at + size];
            at += size;
            part
        };
        record.wram.copy_from_slice(take(WRAM));
        for (word, pair) in record.vram.iter_mut().zip(take(VRAM).as_chunks::<2>().0) {
            *word = u16::from_le_bytes(*pair);
        }
        for (word, pair) in record.cgram.iter_mut().zip(take(CGRAM).as_chunks::<2>().0) {
            *word = u16::from_le_bytes(*pair);
        }
        record.oam.copy_from_slice(take(OAM));
        record.sram.copy_from_slice(take(SRAM));
    }
    Ok(streams.selection)
}

fn raw_tag<T: Copy>(field: &'static str, tag: u8, variants: &[(u8, T)]) -> Result<T, RawError> {
    crate::tagged(tag, variants).ok_or(RawError::Tag { field, tag })
}

#[derive(Default)]
struct DecodedStreams {
    selection: Option<Streams>,
    ppu: PpuRegisters,
    apu_log: Vec<ApuAccess>,
}

fn decode_streams(bytes: &[u8]) -> Result<DecodedStreams, RawError> {
    if bytes.is_empty() {
        return Ok(DecodedStreams::default());
    }
    let short = || RawError::StreamsCutShort(bytes.len());
    let rest = bytes
        .strip_prefix(STREAMS_MAGIC)
        .ok_or(RawError::NoStreamsHeader)?;
    let (&tag, rest) = rest.split_first().ok_or_else(short)?;
    let selection = match tag {
        b'P' => Streams::Ppu,
        b'A' => Streams::PpuAndApuLog,
        _ => return Err(RawError::UnknownStreams(tag)),
    };
    let (ppu, rest) = rest.split_at_checked(PPU_BYTES).ok_or_else(short)?;
    let apu_log = match selection {
        Streams::PpuAndApuLog => decode_apu(rest, bytes.len())?,
        Streams::Ppu if rest.is_empty() => Vec::new(),
        Streams::Ppu => return Err(RawError::TrailingStreams(rest.len())),
    };
    Ok(DecodedStreams {
        selection: Some(selection),
        ppu: decode_ppu(ppu),
        apu_log,
    })
}

fn decode_apu(bytes: &[u8], stream_length: usize) -> Result<Vec<ApuAccess>, RawError> {
    let short = || RawError::StreamsCutShort(stream_length);
    let (count, bytes) = bytes.split_first_chunk::<4>().ok_or_else(short)?;
    let count = usize::try_from(u32::from_le_bytes(*count)).map_err(|_| short())?;
    let length = count.checked_mul(3).ok_or_else(short)?;
    let (accesses, tail) = bytes.split_at_checked(length).ok_or_else(short)?;
    if !tail.is_empty() {
        return Err(RawError::TrailingStreams(tail.len()));
    }
    accesses
        .as_chunks::<3>()
        .0
        .iter()
        .map(|&[kind, port, value]| {
            if port > 3 {
                return Err(RawError::Tag {
                    field: "apu port",
                    tag: port,
                });
            }
            Ok(ApuAccess {
                kind: raw_tag("apu kind", kind, &ApuAccessKind::TAGS)?,
                port,
                value,
            })
        })
        .collect()
}

pub fn read(bytes: &[u8]) -> Result<FrameRecord, RawError> {
    read_with_streams(bytes).map(|(record, _)| record)
}

pub fn read_with_streams(bytes: &[u8]) -> Result<(FrameRecord, Option<Streams>), RawError> {
    let mut record = blank();
    let streams = decode_packet(bytes, &mut record, Expected::Full)?;
    Ok((record, streams))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header() -> [u8; HEADER] {
        let mut bytes = [0; HEADER];
        bytes[..4].copy_from_slice(b"OHR2");
        bytes[4] = 1;
        bytes[9] = b'S';
        bytes[14] = b'N';
        bytes[19] = b'S';
        bytes[41] = b'N';
        bytes[42] = b'R';
        bytes
    }

    fn streams(tag: u8, tail: &[u8]) -> Vec<u8> {
        let mut bytes = header().to_vec();
        bytes.extend_from_slice(b"OHS2");
        bytes.push(tag);
        let mut ppu = [0; PPU_BYTES];
        ppu[0] = 10;
        bytes.extend_from_slice(&ppu);
        bytes.extend_from_slice(tail);
        bytes
    }

    #[test]
    fn selected_capture_must_match_before_the_record_changes() {
        let mut full = header().to_vec();
        full[42] = b'F';
        full.resize(HEADER + MEMORIES, 0);
        full[HEADER] = 0x10;
        let mut registers = header();
        registers[20] = 1;
        let mut record = blank();
        record.wram[0] = 0x20;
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
        assert_eq!(record.wram[0], 0x20);
        assert_eq!(record.video_frame, 0);

        decode_selected(&full, &mut record, Capture::Full, None).unwrap();
        decode_selected(&registers, &mut record, Capture::Registers, None).unwrap();
        assert_eq!(record.wram[0], 0x10);
        assert_eq!(record.video_frame, 1);
    }

    #[test]
    fn selected_streams_use_the_tags_even_when_observations_are_empty() {
        let packets = [
            (None, header().to_vec()),
            (Some(Streams::Ppu), streams(b'P', &[])),
            (Some(Streams::PpuAndApuLog), streams(b'A', &[0; 4])),
        ];
        for (actual, packet) in &packets {
            check_stream_choices(&packets, *actual, packet);
        }
    }

    fn check_stream_choices(
        packets: &[(Option<Streams>, Vec<u8>)],
        actual: Option<Streams>,
        packet: &[u8],
    ) {
        let mut record = blank();
        let mismatches = packets
            .iter()
            .map(|(expected, _)| *expected)
            .filter(|expected| *expected != actual);
        for expected in mismatches {
            record.ppu.inidisp = 0x55;
            let result = decode_selected(packet, &mut record, Capture::Registers, expected);
            assert_eq!(result, Err(RawError::StreamsMismatch { expected, actual }));
            assert_eq!(record.ppu.inidisp, 0x55);
        }
        decode_selected(packet, &mut record, Capture::Registers, actual).unwrap();
        assert!(record.apu_log.is_empty());
    }

    #[test]
    fn legacy_headers_and_tags_are_refused() {
        let mut bytes = [0; HEADER];
        bytes[..4].copy_from_slice(b"OHR1");
        assert_eq!(
            decode(&bytes, &mut blank()),
            Err(RawError::NoHeader(HEADER))
        );

        let bytes = header();
        assert!(decode(&bytes, &mut blank()).is_ok());
        assert!(matches!(
            read(&bytes),
            Err(RawError::ShortOfMemories(HEADER))
        ));
        for (offset, field) in [
            (9, "pad poll"),
            (14, "wait entry"),
            (19, "scan"),
            (41, "cpu mode"),
            (42, "payload"),
        ] {
            let mut malformed = bytes;
            malformed[offset] = 1;
            assert_eq!(
                decode(&malformed, &mut blank()),
                Err(RawError::Tag { field, tag: 1 }),
            );
        }

        let mut unknown_cut = bytes;
        unknown_cut[4] = 3;
        assert_eq!(decode(&unknown_cut, &mut blank()), Err(RawError::Kind(3)));

        let mut old_streams = bytes.to_vec();
        old_streams.extend_from_slice(b"OHS1\x04");
        assert_eq!(
            decode(&old_streams, &mut blank()),
            Err(RawError::NoStreamsHeader)
        );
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
        let apu = streams(b'A', &[1, 0, 0, 0, b'R', 3, 0x42]);
        decode(&apu, &mut record).unwrap();
        assert_eq!(record.apu_log[0].port, 3);
        let mut invalid = streams(b'A', &[1, 0, 0, 0, b'W', 4, 0]);
        invalid[20] = 8;
        assert!(decode(&invalid, &mut record).is_err());
        assert_eq!(record.video_frame, 0);
        assert_eq!(record.apu_log[0].port, 3);
        decode(&header(), &mut record).unwrap();
        assert_eq!(record.ppu, PpuRegisters::default());
        assert!(record.apu_log.is_empty());

        for bytes in [streams(b'P', &[0]), streams(b'A', &[0, 0, 0, 0, 0])] {
            assert_eq!(
                decode(&bytes, &mut record),
                Err(RawError::TrailingStreams(1))
            );
        }
        for bytes in [&ppu[..ppu.len() - 1], &apu[..apu.len() - 1]] {
            assert!(matches!(
                decode(bytes, &mut record),
                Err(RawError::StreamsCutShort(_))
            ));
        }
        for (tag, port, field, bad) in [
            (0, 0, "apu kind", 0),
            (1, 0, "apu kind", 1),
            (b'?', 0, "apu kind", b'?'),
            (b'W', 4, "apu port", 4),
        ] {
            let bytes = streams(b'A', &[1, 0, 0, 0, tag, port, 0x42]);
            assert_eq!(
                decode(&bytes, &mut record),
                Err(RawError::Tag { field, tag: bad })
            );
        }
    }
}
