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

fn decode_ppu(bytes: &[u8]) -> Result<PpuRegisters, RawError> {
    let mut fields = bytes.iter().copied();
    let mut byte = || fields.next().ok_or(RawError::StreamsCutShort(bytes.len()));
    let mut ppu = PpuRegisters {
        inidisp: byte()?,
        obsel: byte()?,
        bgmode: byte()?,
        mosaic: byte()?,
        ..PpuRegisters::default()
    };
    ppu.bg_sc = [byte()?, byte()?, byte()?, byte()?];
    ppu.bg12nba = byte()?;
    ppu.bg34nba = byte()?;
    for layer in &mut ppu.bg_scroll {
        for value in layer.iter_mut() {
            *value = u16::from_le_bytes([byte()?, byte()?]);
        }
    }
    ppu.m7sel = byte()?;
    for value in &mut ppu.m7 {
        *value = i16::from_le_bytes([byte()?, byte()?]);
    }
    ppu.window_select = [byte()?, byte()?, byte()?];
    ppu.window_positions = [byte()?, byte()?, byte()?, byte()?];
    ppu.wbglog = byte()?;
    ppu.wobjlog = byte()?;
    ppu.screens = [byte()?, byte()?, byte()?, byte()?];
    ppu.cgwsel = byte()?;
    ppu.cgadsub = byte()?;
    ppu.fixed_color = [byte()?, byte()?, byte()?];
    ppu.setini = byte()?;
    for channel in &mut ppu.dma {
        for value in channel.iter_mut() {
            *value = byte()?;
        }
    }
    Ok(ppu)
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
            Self::Any | Self::Full | Self::Selected { .. } => Ok(()),
        }
    }

    fn streams(self, actual: Option<Streams>) -> Result<(), RawError> {
        match self {
            Self::Selected {
                streams: expected, ..
            } if actual != expected => Err(RawError::StreamsMismatch { expected, actual }),
            Self::Any | Self::Full | Self::Selected { .. } => Ok(()),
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
    let header = bytes
        .first_chunk::<HEADER>()
        .filter(|data| data.starts_with(MAGIC))
        .ok_or(RawError::NoHeader(bytes.len()))?;
    let capture = match header[42] {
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
    let pad_poll = raw_tag("pad poll", header[9], &PadPoll::TAGS)?;
    let interrupted_pc = u32::from_le_bytes([header[5], header[6], header[7], header[8]]);
    let cut = match header[4] {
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
    let wait_entry = match header[14] {
        b'N' => None,
        b'W' => Some(Beam {
            v: u16::from_le_bytes([header[15], header[16]]),
            h: u16::from_le_bytes([header[17], header[18]]),
        }),
        tag => {
            return Err(RawError::Tag {
                field: "wait entry",
                tag,
            });
        }
    };
    let scan = raw_tag("scan", header[19], &ScanHeight::TAGS)?;
    let cpu = CpuRegisters {
        a: u16::from_le_bytes([header[26], header[27]]),
        x: u16::from_le_bytes([header[28], header[29]]),
        y: u16::from_le_bytes([header[30], header[31]]),
        s: u16::from_le_bytes([header[32], header[33]]),
        pc: u16::from_le_bytes([header[34], header[35]]),
        d: u16::from_le_bytes([header[36], header[37]]),
        k: header[38],
        db: header[39],
        p: header[40],
        mode: raw_tag("cpu mode", header[41], &CpuMode::TAGS)?,
    };
    let end = match capture {
        Capture::Registers => HEADER,
        Capture::Full => HEADER + MEMORIES,
    };
    let streams = decode_streams(
        bytes
            .get(end..)
            .ok_or(RawError::ShortOfMemories(bytes.len()))?,
    )?;
    expected.streams(streams.selection)?;
    record.cut = cut;
    record.joypad_reads = u32::from_le_bytes([header[10], header[11], header[12], header[13]]);
    record.wait_entry = wait_entry;
    record.scan = scan;
    record.video_frame = u32::from_le_bytes([header[20], header[21], header[22], header[23]]);
    record.pad = Pad(u16::from_le_bytes([header[24], header[25]]));
    record.cpu = cpu;
    record.ppu = streams.ppu;
    record.apu_log = streams.apu_log;
    if matches!(capture, Capture::Full) {
        let mut remaining = bytes
            .get(HEADER..)
            .ok_or(RawError::ShortOfMemories(bytes.len()))?;
        let mut take = |size| {
            let (part, rest) = remaining
                .split_at_checked(size)
                .ok_or(RawError::ShortOfMemories(bytes.len()))?;
            remaining = rest;
            Ok::<_, RawError>(part)
        };
        record.wram.copy_from_slice(take(WRAM)?);
        for (word, pair) in record.vram.iter_mut().zip(take(VRAM)?.as_chunks::<2>().0) {
            *word = u16::from_le_bytes(*pair);
        }
        for (word, pair) in record.cgram.iter_mut().zip(take(CGRAM)?.as_chunks::<2>().0) {
            *word = u16::from_le_bytes(*pair);
        }
        record.oam.copy_from_slice(take(OAM)?);
        record.sram.copy_from_slice(take(SRAM)?);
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
    let (&tag, payload) = rest.split_first().ok_or_else(short)?;
    let selection = match tag {
        b'P' => Streams::Ppu,
        b'A' => Streams::PpuAndApuLog,
        _ => return Err(RawError::UnknownStreams(tag)),
    };
    let (ppu, tail) = payload.split_at_checked(PPU_BYTES).ok_or_else(short)?;
    let apu_log = match selection {
        Streams::PpuAndApuLog => decode_apu(tail, bytes.len())?,
        Streams::Ppu if tail.is_empty() => Vec::new(),
        Streams::Ppu => return Err(RawError::TrailingStreams(tail.len())),
    };
    Ok(DecodedStreams {
        selection: Some(selection),
        ppu: decode_ppu(ppu)?,
        apu_log,
    })
}

fn decode_apu(bytes: &[u8], stream_length: usize) -> Result<Vec<ApuAccess>, RawError> {
    let short = || RawError::StreamsCutShort(stream_length);
    let (count, records) = bytes.split_first_chunk::<4>().ok_or_else(short)?;
    let total = usize::try_from(u32::from_le_bytes(*count)).map_err(|_| short())?;
    let length = total.checked_mul(3).ok_or_else(short)?;
    let (accesses, tail) = records.split_at_checked(length).ok_or_else(short)?;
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
mod tests;
