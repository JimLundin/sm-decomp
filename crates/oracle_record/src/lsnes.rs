use crate::codec::WireField;
use crate::codec::{CodecError, Reader};
use crate::{
    ApuAccess, ApuAccessKind, Beam, CpuRegisters, Cut, FrameRecord, Nmi, NmiKind, Pad, PadPoll,
    PpuRegisters, ScanHeight, Tagged,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Capture {
    Registers,
    Full,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Streams {
    Ppu,
    PpuWithApu,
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
        field: WireField,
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
            Self::Tag { field, tag } => write!(f, "{}: tag {tag}", field.name()),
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
        cpu: CpuRegisters::ZERO,
        wram: std::iter::repeat_n(0, WRAM).collect(),
        vram: std::iter::repeat_n(0, VRAM / 2).collect(),
        cgram: std::iter::repeat_n(0, CGRAM / 2).collect(),
        oam: std::iter::repeat_n(0, OAM).collect(),
        sram: std::iter::repeat_n(0, SRAM).collect(),
        ppu: PpuRegisters::default(),
        apu_log: Vec::new(),
        hits: Vec::new(),
    }
}

fn decode_ppu(bytes: &[u8]) -> Result<PpuRegisters, RawError> {
    Reader { rest: bytes }
        .captured_ppu()
        .map_err(|_| RawError::StreamsCutShort(bytes.len()))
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
            Self::Any => Ok(()),
            Self::Full => full_capture(actual, length),
            Self::Selected {
                capture: expected, ..
            } => selected_capture(expected, actual),
        }
    }

    fn streams(self, actual: Option<Streams>) -> Result<(), RawError> {
        match self {
            Self::Any | Self::Full => Ok(()),
            Self::Selected {
                streams: expected, ..
            } => selected_streams(expected, actual),
        }
    }
}

fn full_capture(actual: Capture, length: usize) -> Result<(), RawError> {
    if actual == Capture::Full {
        Ok(())
    } else {
        Err(RawError::ShortOfMemories(length))
    }
}

fn selected_capture(expected: Capture, actual: Capture) -> Result<(), RawError> {
    if actual == expected {
        Ok(())
    } else {
        Err(RawError::CaptureMismatch { expected, actual })
    }
}

fn selected_streams(expected: Option<Streams>, actual: Option<Streams>) -> Result<(), RawError> {
    if actual == expected {
        Ok(())
    } else {
        Err(RawError::StreamsMismatch { expected, actual })
    }
}

pub fn decode(bytes: &[u8], record: &mut FrameRecord) -> Result<(), RawError> {
    let _ = decode_packet(bytes, record, Expected::Any)?;
    Ok(())
}

pub fn decode_selected(
    bytes: &[u8],
    record: &mut FrameRecord,
    capture: Capture,
    streams: Option<Streams>,
) -> Result<(), RawError> {
    let _ = decode_packet(bytes, record, Expected::Selected { capture, streams })?;
    Ok(())
}

struct Header {
    cut: Cut,
    joypad_reads: u32,
    wait_entry: Option<Beam>,
    scan: ScanHeight,
    video_frame: u32,
    pad: Pad,
    cpu: CpuRegisters,
}

fn read_cut(fields: &mut Reader) -> Result<Cut, CodecError> {
    let tag = fields.u8(WireField::Cut)?;
    let interrupted_pc = fields.u32(WireField::InterruptedPcRaw)?;
    let pad_poll = fields.tag(WireField::PadPoll, &PadPoll::TAGS)?;
    match tag {
        0 => Ok(Cut::NmiReturn(Nmi {
            kind: if crate::game::is_wait_site(interrupted_pc) {
                NmiKind::Requested
            } else {
                NmiKind::Overrun
            },
            interrupted_pc,
            pad_poll,
        })),
        1 => Ok(Cut::VblankWithoutNmi),
        2 => Ok(Cut::NmiStillRunning { interrupted_pc }),
        _ => Err(WireField::Cut.bad_tag(tag)),
    }
}

fn read_wait(fields: &mut Reader) -> Result<Option<Beam>, CodecError> {
    let tag = fields.u8(WireField::WaitEntryRaw)?;
    let beam = fields.beam()?;
    match tag {
        b'N' => Ok(None),
        b'W' => Ok(Some(beam)),
        _ => Err(WireField::WaitEntryRaw.bad_tag(tag)),
    }
}

fn read_header(bytes: &[u8]) -> Result<Header, CodecError> {
    let mut fields = Reader { rest: bytes };
    let header = Header {
        cut: read_cut(&mut fields)?,
        joypad_reads: fields.u32(WireField::JoypadReadsRaw)?,
        wait_entry: read_wait(&mut fields)?,
        scan: fields.tag(WireField::Scan, &ScanHeight::TAGS)?,
        video_frame: fields.u32(WireField::VideoFrameRaw)?,
        pad: Pad(fields.u16(WireField::Pad)?),
        cpu: fields.cpu()?,
    };
    fields.finished(header)
}

const fn header_error(error: CodecError) -> RawError {
    match error {
        CodecError::BadTag {
            field: WireField::Cut,
            tag,
        } => RawError::Kind(tag),
        CodecError::BadTag { field, tag } => RawError::Tag { field, tag },
        CodecError::BadMagic
        | CodecError::BadVersion(_)
        | CodecError::Truncated(_)
        | CodecError::TooLong(_)
        | CodecError::Trailing(_)
        | CodecError::NoBase => RawError::NoHeader(HEADER),
    }
}

const fn capture_mode(tag: u8, length: usize) -> Result<Capture, RawError> {
    match tag {
        b'F' => {
            if length >= HEADER + MEMORIES {
                Ok(Capture::Full)
            } else {
                Err(RawError::ShortOfMemories(length))
            }
        }
        b'R' => Ok(Capture::Registers),
        _ => Err(RawError::Tag {
            field: WireField::Payload,
            tag,
        }),
    }
}

fn decode_packet(
    bytes: &[u8],
    record: &mut FrameRecord,
    expected: Expected,
) -> Result<Option<Streams>, RawError> {
    let (&tag, fields) = bytes
        .first_chunk::<HEADER>()
        .and_then(|data| data.strip_prefix(MAGIC))
        .and_then(<[u8]>::split_last)
        .ok_or(RawError::NoHeader(bytes.len()))?;
    let capture = capture_mode(tag, bytes.len())?;
    expected.capture(capture, bytes.len())?;
    let header = read_header(fields).map_err(header_error)?;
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
    let selection = streams.selection;
    record.apply_capture(&header, streams);
    if matches!(capture, Capture::Full) {
        record.load_memories(bytes)?;
    }
    Ok(selection)
}

impl FrameRecord {
    fn apply_capture(&mut self, header: &Header, streams: DecodedStreams) {
        self.cut = header.cut;
        self.joypad_reads = header.joypad_reads;
        self.wait_entry = header.wait_entry;
        self.scan = header.scan;
        self.video_frame = header.video_frame;
        self.pad = header.pad;
        self.cpu = header.cpu;
        self.ppu = streams.ppu;
        self.apu_log = streams.apu_log;
    }

    fn load_memories(&mut self, bytes: &[u8]) -> Result<(), RawError> {
        let mut remaining = bytes
            .get(HEADER..)
            .ok_or(RawError::ShortOfMemories(bytes.len()))?;
        let mut take = |size| {
            remaining
                .split_off(..size)
                .ok_or(RawError::ShortOfMemories(bytes.len()))
        };
        self.wram.copy_from_slice(take(WRAM)?);
        let (video, _) = take(VRAM)?.as_chunks::<2>();
        self.vram = video.iter().map(|&pair| u16::from_le_bytes(pair)).collect();
        let (colors, _) = take(CGRAM)?.as_chunks::<2>();
        self.cgram = colors
            .iter()
            .map(|&pair| u16::from_le_bytes(pair))
            .collect();
        self.oam.copy_from_slice(take(OAM)?);
        self.sram.copy_from_slice(take(SRAM)?);
        Ok(())
    }
}

fn raw_tag<T: Copy>(field: WireField, tag: u8, variants: &[Tagged<T>]) -> Result<T, RawError> {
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
        Ok(DecodedStreams::default())
    } else {
        decode_present_streams(bytes)
    }
}

fn decode_present_streams(bytes: &[u8]) -> Result<DecodedStreams, RawError> {
    let short = || RawError::StreamsCutShort(bytes.len());
    let rest = bytes
        .strip_prefix(STREAMS_MAGIC)
        .ok_or(RawError::NoStreamsHeader)?;
    let (&tag, payload) = rest.split_first().ok_or_else(short)?;
    let selection = match tag {
        b'P' => Ok(Streams::Ppu),
        b'A' => Ok(Streams::PpuWithApu),
        _ => Err(RawError::UnknownStreams(tag)),
    }?;
    let (ppu, tail) = payload.split_at_checked(PPU_BYTES).ok_or_else(short)?;
    let apu_log = match selection {
        Streams::PpuWithApu => decode_apu(tail, bytes.len()),
        Streams::Ppu => {
            if tail.is_empty() {
                Ok(Vec::new())
            } else {
                Err(RawError::TrailingStreams(tail.len()))
            }
        }
    }?;
    Ok(DecodedStreams {
        selection: Some(selection),
        ppu: decode_ppu(ppu)?,
        apu_log,
    })
}

const APU_ROW_WIDTH: usize = 3;

struct ApuRow {
    kind: u8,
    port: u8,
    value: u8,
}

impl ApuRow {
    fn decode(bytes: [u8; APU_ROW_WIDTH]) -> Result<ApuAccess, RawError> {
        let [kind, port, value] = bytes;
        Self { kind, port, value }.admit()
    }

    fn admit(self) -> Result<ApuAccess, RawError> {
        let Self { kind, port, value } = self;
        if port > 3 {
            Err(RawError::Tag {
                field: WireField::ApuPort,
                tag: port,
            })
        } else {
            Ok(ApuAccess {
                kind: raw_tag(WireField::ApuKind, kind, &ApuAccessKind::TAGS)?,
                port,
                value,
            })
        }
    }
}

fn decode_apu(bytes: &[u8], stream_length: usize) -> Result<Vec<ApuAccess>, RawError> {
    let short = || RawError::StreamsCutShort(stream_length);
    let (&count, records) = bytes.split_first_chunk::<4>().ok_or_else(short)?;
    let total = usize::try_from(u32::from_le_bytes(count))
        .ok()
        .ok_or_else(short)?;
    let length = total.checked_mul(APU_ROW_WIDTH).ok_or_else(short)?;
    let (accesses, tail) = records.split_at_checked(length).ok_or_else(short)?;
    if tail.is_empty() {
        let (entries, _) = accesses.as_chunks::<APU_ROW_WIDTH>();
        entries.iter().copied().map(ApuRow::decode).collect()
    } else {
        Err(RawError::TrailingStreams(tail.len()))
    }
}

pub struct StreamedRecord {
    pub record: FrameRecord,
    pub streams: Option<Streams>,
}

pub fn read(bytes: &[u8]) -> Result<FrameRecord, RawError> {
    read_with_streams(bytes).map(|read| read.record)
}

pub fn read_with_streams(bytes: &[u8]) -> Result<StreamedRecord, RawError> {
    let mut record = blank();
    let streams = decode_packet(bytes, &mut record, Expected::Full)?;
    Ok(StreamedRecord { record, streams })
}

#[cfg(test)]
mod tests;
