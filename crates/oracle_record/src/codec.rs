use crate::{
    ApuAccess, ApuAccessKind, Beam, CpuMode, CpuRegisters, Cut, FrameRecord, Hit, Nmi, NmiKind,
    Pad, PadPoll, PpuRegisters, ScanHeight,
};
use core::fmt;

pub const MAGIC: [u8; 4] = *b"SMFR";
pub const VERSION: u8 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodecError {
    BadMagic,
    BadVersion(u8),
    Truncated(&'static str),
    BadTag { field: &'static str, tag: u8 },
    TooLong(&'static str),
    Trailing(usize),
    NoBase,
}

impl fmt::Display for CodecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadMagic => f.write_str("not an encoded frame record"),
            Self::BadVersion(version) => write!(f, "record encoding version {version}"),
            Self::Truncated(field) => write!(f, "the bytes end inside {field}"),
            Self::BadTag { field, tag } => write!(f, "{field}: tag {tag}"),
            Self::TooLong(field) => write!(f, "{field}: too long"),
            Self::Trailing(count) => write!(f, "{count} bytes after the record"),
            Self::NoBase => f.write_str("changes without the record before"),
        }
    }
}

impl std::error::Error for CodecError {}

#[derive(Clone, Copy)]
pub(crate) enum Payload {
    Complete,
    LeanHeader,
}

impl Payload {
    const fn stored<T>(self, values: &[T]) -> &[T] {
        match self {
            Self::Complete => values,
            Self::LeanHeader => &[],
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum WireField {
    ApuKind,
    ApuPort,
    ApuValue,
    ApuLog,
    BeamH,
    BeamV,
    Cgram,
    CpuA,
    CpuD,
    CpuDb,
    CpuK,
    CpuMode,
    CpuP,
    CpuPc,
    CpuS,
    CpuX,
    CpuY,
    Cut,
    HitPc,
    HitPeek,
    Hits,
    Index,
    InterruptedPcRaw,
    InterruptedPc,
    JoypadReadsRaw,
    JoypadReads,
    Kind,
    Lengths,
    Magic,
    Memories,
    NmiKind,
    Oam,
    Pad,
    PadPoll,
    Ppu,
    Rest,
    Run,
    RunGap,
    RunLength,
    Runs,
    Scan,
    Sram,
    Version,
    VideoFrameRaw,
    VideoFrame,
    Vram,
    WaitEntryRaw,
    WaitEntry,
    Wram,
}

impl WireField {
    const fn name(self) -> &'static str {
        match self {
            Self::ApuKind => "apu kind",
            Self::ApuPort => "apu port",
            Self::ApuValue => "apu value",
            Self::ApuLog => "apu_log",
            Self::BeamH => "beam h",
            Self::BeamV => "beam v",
            Self::Cgram => "cgram",
            Self::CpuA => "cpu a",
            Self::CpuD => "cpu d",
            Self::CpuDb => "cpu db",
            Self::CpuK => "cpu k",
            Self::CpuMode => "cpu mode",
            Self::CpuP => "cpu p",
            Self::CpuPc => "cpu pc",
            Self::CpuS => "cpu s",
            Self::CpuX => "cpu x",
            Self::CpuY => "cpu y",
            Self::Cut => "cut",
            Self::HitPc => "hit pc",
            Self::HitPeek => "hit peek",
            Self::Hits => "hits",
            Self::Index => "index",
            Self::InterruptedPcRaw => "interrupted pc",
            Self::InterruptedPc => "interrupted_pc",
            Self::JoypadReadsRaw => "joypad reads",
            Self::JoypadReads => "joypad_reads",
            Self::Kind => "kind",
            Self::Lengths => "lengths",
            Self::Magic => "magic",
            Self::Memories => "memories",
            Self::NmiKind => "nmi kind",
            Self::Oam => "oam",
            Self::Pad => "pad",
            Self::PadPoll => "pad poll",
            Self::Ppu => "ppu",
            Self::Rest => "rest",
            Self::Run => "run",
            Self::RunGap => "run gap",
            Self::RunLength => "run length",
            Self::Runs => "runs",
            Self::Scan => "scan",
            Self::Sram => "sram",
            Self::Version => "version",
            Self::VideoFrameRaw => "video frame",
            Self::VideoFrame => "video_frame",
            Self::Vram => "vram",
            Self::WaitEntryRaw => "wait entry",
            Self::WaitEntry => "wait_entry",
            Self::Wram => "wram",
        }
    }

    pub(crate) const fn truncated(self) -> CodecError {
        CodecError::Truncated(self.name())
    }

    pub(crate) const fn too_long(self) -> CodecError {
        CodecError::TooLong(self.name())
    }

    pub(crate) const fn bad_tag(self, tag: u8) -> CodecError {
        CodecError::BadTag {
            field: self.name(),
            tag,
        }
    }
}

pub fn encode(record: &FrameRecord, out: &mut Vec<u8>) -> Result<(), CodecError> {
    encode_payload(record, Payload::Complete, out)
}

pub(crate) fn encode_payload(
    record: &FrameRecord,
    payload: Payload,
    out: &mut Vec<u8>,
) -> Result<(), CodecError> {
    let start = out.len();
    let result = encode_into(record, payload, out);
    if result.is_err() {
        out.truncate(start);
    }
    result
}

fn encode_into(
    record: &FrameRecord,
    payload: Payload,
    out: &mut Vec<u8>,
) -> Result<(), CodecError> {
    let mut w = Writer(out);
    w.bytes(&MAGIC);
    w.u8(VERSION);
    w.u64(record.index);
    w.u32(record.video_frame);
    w.u16(record.pad.0);
    match record.cut {
        Cut::NmiReturn(nmi) => {
            w.u8(0);
            w.u8(nmi.kind.tag().byte);
            w.u32(nmi.interrupted_pc);
            w.u8(nmi.pad_poll.tag().byte);
        }
        Cut::VblankWithoutNmi => w.u8(1),
        Cut::NmiStillRunning { interrupted_pc } => {
            w.u8(2);
            w.u32(interrupted_pc);
        }
    }
    w.u32(record.joypad_reads);
    w.optional_beam(record.wait_entry);
    w.u8(record.scan.tag().byte);
    w.cpu(&record.cpu);
    w.seq8(payload.stored(&record.wram), WireField::Wram)?;
    w.seq16(payload.stored(&record.vram), WireField::Vram)?;
    w.seq16(payload.stored(&record.cgram), WireField::Cgram)?;
    w.seq8(payload.stored(&record.oam), WireField::Oam)?;
    w.seq8(payload.stored(&record.sram), WireField::Sram)?;
    w.ppu(&record.ppu);
    w.len(record.apu_log.len(), WireField::ApuLog)?;
    for access in &record.apu_log {
        w.u8(access.kind.tag().byte);
        w.u8(access.port);
        w.u8(access.value);
    }
    let hits = payload.stored(&record.hits);
    w.len(hits.len(), WireField::Hits)?;
    for hit in hits {
        w.u32(hit.pc);
        w.beam(hit.beam);
        w.bytes(&hit.peek);
    }
    Ok(())
}

pub fn decode(bytes: &[u8]) -> Result<FrameRecord, CodecError> {
    let mut r = Reader { rest: bytes };
    if r.array::<4>(WireField::Magic)? != MAGIC {
        return Err(CodecError::BadMagic);
    }
    let version = r.u8(WireField::Version)?;
    if version != VERSION {
        return Err(CodecError::BadVersion(version));
    }
    let index = r.u64(WireField::Index)?;
    let video_frame = r.u32(WireField::VideoFrame)?;
    let pad = Pad(r.u16(WireField::Pad)?);
    let cut = match r.u8(WireField::Cut)? {
        0 => {
            let kind = r.tag(WireField::NmiKind, &NmiKind::TAGS)?;
            Cut::NmiReturn(Nmi {
                kind,
                interrupted_pc: r.u32(WireField::InterruptedPc)?,
                pad_poll: r.tag(WireField::PadPoll, &PadPoll::TAGS)?,
            })
        }
        1 => Cut::VblankWithoutNmi,
        2 => Cut::NmiStillRunning {
            interrupted_pc: r.u32(WireField::InterruptedPc)?,
        },
        tag => return Err(WireField::Cut.bad_tag(tag)),
    };
    let joypad_reads = r.u32(WireField::JoypadReads)?;
    let wait_entry = r.option(WireField::WaitEntry, Reader::beam)?;
    let scan = r.tag(WireField::Scan, &ScanHeight::TAGS)?;
    let cpu = r.cpu()?;
    let wram = r.seq8(WireField::Wram)?;
    let vram = r.seq16(WireField::Vram)?;
    let cgram = r.seq16(WireField::Cgram)?;
    let oam = r.seq8(WireField::Oam)?;
    let sram = r.seq8(WireField::Sram)?;
    let ppu = r.ppu()?;
    let apu_log = r.list(WireField::ApuLog, Reader::apu_access)?;
    let hits = r.list(WireField::Hits, Reader::hit)?;
    if r.rest.is_empty() {
        Ok(FrameRecord {
            index,
            video_frame,
            pad,
            cut,
            joypad_reads,
            wait_entry,
            scan,
            cpu,
            wram,
            vram,
            cgram,
            oam,
            sram,
            ppu,
            apu_log,
            hits,
        })
    } else {
        Err(CodecError::Trailing(r.rest.len()))
    }
}

struct Writer<'a>(&'a mut Vec<u8>);

impl Writer<'_> {
    fn bytes(&mut self, bytes: &[u8]) {
        self.0.extend_from_slice(bytes);
    }

    fn u8(&mut self, value: u8) {
        self.0.push(value);
    }

    fn u16(&mut self, value: u16) {
        self.bytes(&value.to_le_bytes());
    }

    fn u32(&mut self, value: u32) {
        self.bytes(&value.to_le_bytes());
    }

    fn u64(&mut self, value: u64) {
        self.bytes(&value.to_le_bytes());
    }

    fn len(&mut self, len: usize, field: WireField) -> Result<(), CodecError> {
        self.u32(u32::try_from(len).map_err(|_| field.too_long())?);
        Ok(())
    }

    fn seq8(&mut self, bytes: &[u8], field: WireField) -> Result<(), CodecError> {
        self.len(bytes.len(), field)?;
        self.bytes(bytes);
        Ok(())
    }

    fn seq16(&mut self, words: &[u16], field: WireField) -> Result<(), CodecError> {
        self.len(words.len(), field)?;
        for &word in words {
            self.u16(word);
        }
        Ok(())
    }

    fn optional_beam(&mut self, value: Option<Beam>) {
        match value {
            Some(present) => {
                self.u8(1);
                self.beam(present);
            }
            None => self.u8(0),
        }
    }

    fn beam(&mut self, beam: Beam) {
        self.u16(beam.v);
        self.u16(beam.h);
    }

    fn cpu(&mut self, cpu: &CpuRegisters) {
        let &CpuRegisters {
            a,
            x,
            y,
            s,
            pc,
            d,
            k,
            db,
            p,
            mode,
        } = cpu;
        for word in [a, x, y, s, pc, d] {
            self.u16(word);
        }
        self.bytes(&[k, db, p]);
        self.u8(mode.tag().byte);
    }

    fn ppu(&mut self, ppu: &PpuRegisters) {
        let &PpuRegisters {
            inidisp,
            obsel,
            bgmode,
            mosaic,
            bg_sc,
            bg12nba,
            bg34nba,
            bg_scroll,
            m7sel,
            m7,
            window_select,
            window_positions,
            wbglog,
            wobjlog,
            screens,
            cgwsel,
            cgadsub,
            fixed_color,
            setini,
            nmitimen,
            htime,
            vtime,
            hdmaen,
            memsel,
            dma,
        } = ppu;
        self.bytes(&[inidisp, obsel, bgmode, mosaic]);
        self.bytes(&bg_sc);
        self.bytes(&[bg12nba, bg34nba]);
        for &scroll in bg_scroll.as_flattened() {
            self.u16(scroll);
        }
        self.u8(m7sel);
        for value in m7 {
            self.bytes(&value.to_le_bytes());
        }
        self.bytes(&window_select);
        self.bytes(&window_positions);
        self.bytes(&[wbglog, wobjlog]);
        self.bytes(&screens);
        self.bytes(&[cgwsel, cgadsub]);
        self.bytes(&fixed_color);
        self.bytes(&[setini, nmitimen]);
        self.u16(htime);
        self.u16(vtime);
        self.bytes(&[hdmaen, memsel]);
        self.bytes(dma.as_flattened());
    }
}

pub(crate) struct Reader<'a> {
    pub(crate) rest: &'a [u8],
}

impl Reader<'_> {
    fn array<const N: usize>(&mut self, field: WireField) -> Result<[u8; N], CodecError> {
        let (head, rest) = self
            .rest
            .split_first_chunk::<N>()
            .ok_or_else(|| field.truncated())?;
        self.rest = rest;
        Ok(*head)
    }

    pub(crate) fn u8(&mut self, field: WireField) -> Result<u8, CodecError> {
        self.array::<1>(field).map(u8::from_le_bytes)
    }

    pub(crate) fn tag<T: Copy>(
        &mut self,
        field: WireField,
        variants: &[crate::Tagged<T>],
    ) -> Result<T, CodecError> {
        let tag = self.u8(field)?;
        crate::tagged(tag, variants).ok_or_else(|| field.bad_tag(tag))
    }

    pub(crate) fn u16(&mut self, field: WireField) -> Result<u16, CodecError> {
        self.array(field).map(u16::from_le_bytes)
    }

    fn i16(&mut self, field: WireField) -> Result<i16, CodecError> {
        self.array(field).map(i16::from_le_bytes)
    }

    pub(crate) fn u32(&mut self, field: WireField) -> Result<u32, CodecError> {
        self.array(field).map(u32::from_le_bytes)
    }

    fn u64(&mut self, field: WireField) -> Result<u64, CodecError> {
        self.array(field).map(u64::from_le_bytes)
    }

    fn len(&mut self, field: WireField) -> Result<usize, CodecError> {
        usize::try_from(self.u32(field)?).map_err(|_| field.too_long())
    }

    fn take(&mut self, field: WireField, count: usize) -> Result<&[u8], CodecError> {
        let (head, rest) = self
            .rest
            .split_at_checked(count)
            .ok_or_else(|| field.truncated())?;
        self.rest = rest;
        Ok(head)
    }

    fn seq8(&mut self, field: WireField) -> Result<Box<[u8]>, CodecError> {
        let len = self.len(field)?;
        self.take(field, len).map(Box::from)
    }

    fn seq16(&mut self, field: WireField) -> Result<Box<[u16]>, CodecError> {
        let len = self.len(field)?;
        let bytes = len.checked_mul(2).ok_or_else(|| field.too_long())?;
        let (words, _) = self.take(field, bytes)?.as_chunks::<2>();
        Ok(words.iter().map(|&pair| u16::from_le_bytes(pair)).collect())
    }

    fn list<T>(
        &mut self,
        field: WireField,
        mut item: impl FnMut(&mut Self) -> Result<T, CodecError>,
    ) -> Result<Vec<T>, CodecError> {
        let len = self.len(field)?;
        (0..len).map(|_| item(self)).collect()
    }

    fn option<T>(
        &mut self,
        field: WireField,
        read: impl FnOnce(&mut Self) -> Result<T, CodecError>,
    ) -> Result<Option<T>, CodecError> {
        match self.u8(field)? {
            0 => Ok(None),
            1 => read(self).map(Some),
            tag => Err(field.bad_tag(tag)),
        }
    }

    fn apu_access(&mut self) -> Result<ApuAccess, CodecError> {
        let kind = self.tag(WireField::ApuKind, &ApuAccessKind::TAGS)?;
        let port = self.u8(WireField::ApuPort)?;
        if port > 3 {
            Err(WireField::ApuPort.bad_tag(port))
        } else {
            Ok(ApuAccess {
                kind,
                port,
                value: self.u8(WireField::ApuValue)?,
            })
        }
    }

    fn hit(&mut self) -> Result<Hit, CodecError> {
        Ok(Hit {
            pc: self.u32(WireField::HitPc)?,
            beam: self.beam()?,
            peek: self.array(WireField::HitPeek)?,
        })
    }

    pub(crate) fn beam(&mut self) -> Result<Beam, CodecError> {
        Ok(Beam {
            v: self.u16(WireField::BeamV)?,
            h: self.u16(WireField::BeamH)?,
        })
    }

    pub(crate) fn cpu(&mut self) -> Result<CpuRegisters, CodecError> {
        Ok(CpuRegisters {
            a: self.u16(WireField::CpuA)?,
            x: self.u16(WireField::CpuX)?,
            y: self.u16(WireField::CpuY)?,
            s: self.u16(WireField::CpuS)?,
            pc: self.u16(WireField::CpuPc)?,
            d: self.u16(WireField::CpuD)?,
            k: self.u8(WireField::CpuK)?,
            db: self.u8(WireField::CpuDb)?,
            p: self.u8(WireField::CpuP)?,
            mode: self.tag(WireField::CpuMode, &CpuMode::TAGS)?,
        })
    }

    fn display(&mut self) -> Result<PpuRegisters, CodecError> {
        let field = WireField::Ppu;
        let [inidisp, obsel, bgmode, mosaic] = self.array(field)?;
        let bg_sc = self.array(field)?;
        let [bg12nba, bg34nba] = self.array(field)?;
        let mut bg_scroll = [[0; 2]; 4];
        for scroll in bg_scroll.as_flattened_mut() {
            *scroll = self.u16(field)?;
        }
        let m7sel = self.u8(field)?;
        let mut m7 = [0; 6];
        for value in &mut m7 {
            *value = self.i16(field)?;
        }
        Ok(PpuRegisters {
            inidisp,
            obsel,
            bgmode,
            mosaic,
            bg_sc,
            bg12nba,
            bg34nba,
            bg_scroll,
            m7sel,
            m7,
            window_select: self.array(field)?,
            window_positions: self.array(field)?,
            wbglog: self.u8(field)?,
            wobjlog: self.u8(field)?,
            screens: self.array(field)?,
            cgwsel: self.u8(field)?,
            cgadsub: self.u8(field)?,
            fixed_color: self.array(field)?,
            setini: self.u8(field)?,
            ..PpuRegisters::default()
        })
    }

    fn dma(&mut self) -> Result<[[u8; 11]; 8], CodecError> {
        let mut dma = [[0; 11]; 8];
        for channel in &mut dma {
            *channel = self.array(WireField::Ppu)?;
        }
        Ok(dma)
    }

    pub(crate) fn captured_ppu(&mut self) -> Result<PpuRegisters, CodecError> {
        let display = self.display()?;
        Ok(PpuRegisters {
            dma: self.dma()?,
            ..display
        })
    }

    fn ppu(&mut self) -> Result<PpuRegisters, CodecError> {
        let display = self.display()?;
        Ok(PpuRegisters {
            nmitimen: self.u8(WireField::Ppu)?,
            htime: self.u16(WireField::Ppu)?,
            vtime: self.u16(WireField::Ppu)?,
            hdmaen: self.u8(WireField::Ppu)?,
            memsel: self.u8(WireField::Ppu)?,
            dma: self.dma()?,
            ..display
        })
    }
}

#[cfg(test)]
mod tests;
