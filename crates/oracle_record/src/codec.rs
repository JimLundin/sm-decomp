use crate::{
    ApuAccess, ApuAccessKind, Beam, CpuMode, CpuRegisters, Cut, FrameRecord, Hit, Nmi, NmiKind,
    Pad, PadPoll, PpuRegisters, ScanHeight,
};
use core::fmt;

pub const MAGIC: &[u8; 4] = b"SMFR";
pub const VERSION: u8 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodecError {
    BadMagic,
    BadVersion(u8),
    Truncated(WireField),
    BadTag { field: WireField, tag: u8 },
    TooLong(WireField),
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WireField {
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
    Payload,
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

impl fmt::Display for WireField {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ApuKind => f.write_str("apu kind"),
            Self::ApuPort => f.write_str("apu port"),
            Self::ApuValue => f.write_str("apu value"),
            Self::ApuLog => f.write_str("apu_log"),
            Self::BeamH => f.write_str("beam h"),
            Self::BeamV => f.write_str("beam v"),
            Self::Cgram => f.write_str("cgram"),
            Self::CpuA => f.write_str("cpu a"),
            Self::CpuD => f.write_str("cpu d"),
            Self::CpuDb => f.write_str("cpu db"),
            Self::CpuK => f.write_str("cpu k"),
            Self::CpuMode => f.write_str("cpu mode"),
            Self::CpuP => f.write_str("cpu p"),
            Self::CpuPc => f.write_str("cpu pc"),
            Self::CpuS => f.write_str("cpu s"),
            Self::CpuX => f.write_str("cpu x"),
            Self::CpuY => f.write_str("cpu y"),
            Self::Cut => f.write_str("cut"),
            Self::HitPc => f.write_str("hit pc"),
            Self::HitPeek => f.write_str("hit peek"),
            Self::Hits => f.write_str("hits"),
            Self::Index => f.write_str("index"),
            Self::InterruptedPcRaw => f.write_str("interrupted pc"),
            Self::InterruptedPc => f.write_str("interrupted_pc"),
            Self::JoypadReadsRaw => f.write_str("joypad reads"),
            Self::JoypadReads => f.write_str("joypad_reads"),
            Self::Kind => f.write_str("kind"),
            Self::Lengths => f.write_str("lengths"),
            Self::Magic => f.write_str("magic"),
            Self::Memories => f.write_str("memories"),
            Self::NmiKind => f.write_str("nmi kind"),
            Self::Oam => f.write_str("oam"),
            Self::Pad => f.write_str("pad"),
            Self::PadPoll => f.write_str("pad poll"),
            Self::Payload => f.write_str("payload"),
            Self::Ppu => f.write_str("ppu"),
            Self::Rest => f.write_str("rest"),
            Self::Run => f.write_str("run"),
            Self::RunGap => f.write_str("run gap"),
            Self::RunLength => f.write_str("run length"),
            Self::Runs => f.write_str("runs"),
            Self::Scan => f.write_str("scan"),
            Self::Sram => f.write_str("sram"),
            Self::Version => f.write_str("version"),
            Self::VideoFrameRaw => f.write_str("video frame"),
            Self::VideoFrame => f.write_str("video_frame"),
            Self::Vram => f.write_str("vram"),
            Self::WaitEntryRaw => f.write_str("wait entry"),
            Self::WaitEntry => f.write_str("wait_entry"),
            Self::Wram => f.write_str("wram"),
        }
    }
}

impl WireField {
    pub(crate) const fn truncated(self) -> CodecError {
        CodecError::Truncated(self)
    }

    pub(crate) const fn too_long(self) -> CodecError {
        CodecError::TooLong(self)
    }

    pub(crate) const fn bad_tag(self, tag: u8) -> CodecError {
        CodecError::BadTag { field: self, tag }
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
    out.extend_from_slice(MAGIC);
    out.push(VERSION);
    write_u64(out, record.index);
    write_u32(out, record.video_frame);
    let Pad(pad) = record.pad;
    write_u16(out, pad);
    write_cut(out, record.cut);
    write_u32(out, record.joypad_reads);
    write_optional_beam(out, record.wait_entry);
    out.push(record.scan.tag().byte);
    write_cpu(out, &record.cpu);
    write_seq8(out, payload.stored(&record.wram), WireField::Wram)?;
    write_seq16(out, payload.stored(&record.vram), WireField::Vram)?;
    write_seq16(out, payload.stored(&record.cgram), WireField::Cgram)?;
    write_seq8(out, payload.stored(&record.oam), WireField::Oam)?;
    write_seq8(out, payload.stored(&record.sram), WireField::Sram)?;
    write_ppu(out, &record.ppu);
    write_observations(record, payload, out)
}

fn write_cut(out: &mut Vec<u8>, cut: Cut) {
    match cut {
        Cut::NmiReturn(nmi) => {
            out.push(0);
            out.push(nmi.kind.tag().byte);
            write_u32(out, nmi.interrupted_pc);
            out.push(nmi.pad_poll.tag().byte);
        }
        Cut::VblankWithoutNmi => out.push(1),
        Cut::NmiStillRunning { interrupted_pc } => {
            out.push(2);
            write_u32(out, interrupted_pc);
        }
    }
}

fn write_observations(
    record: &FrameRecord,
    payload: Payload,
    out: &mut Vec<u8>,
) -> Result<(), CodecError> {
    write_len(out, record.apu_log.len(), WireField::ApuLog)?;
    for access in &record.apu_log {
        out.push(access.kind.tag().byte);
        out.push(access.port);
        out.push(access.value);
    }
    let hits = payload.stored(&record.hits);
    write_len(out, hits.len(), WireField::Hits)?;
    for hit in hits {
        write_u32(out, hit.pc);
        write_beam(out, hit.beam);
        out.extend_from_slice(&hit.peek);
    }
    Ok(())
}

pub fn decode(bytes: &[u8]) -> Result<FrameRecord, CodecError> {
    let mut r = Reader { rest: bytes };
    r.magic(MAGIC)?;
    r.version(VERSION)?;
    let index = r.u64(WireField::Index)?;
    let video_frame = r.u32(WireField::VideoFrame)?;
    let pad = Pad(r.u16(WireField::Pad)?);
    let cut = r.cut()?;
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
    r.finished(FrameRecord {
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
}

fn write_u16(out: &mut Vec<u8>, value: u16) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn write_u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn write_u64(out: &mut Vec<u8>, value: u64) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn write_len(out: &mut Vec<u8>, len: usize, field: WireField) -> Result<(), CodecError> {
    write_u32(out, u32::try_from(len).map_err(|_| field.too_long())?);
    Ok(())
}

fn write_seq8(out: &mut Vec<u8>, bytes: &[u8], field: WireField) -> Result<(), CodecError> {
    write_len(out, bytes.len(), field)?;
    out.extend_from_slice(bytes);
    Ok(())
}

fn write_seq16(out: &mut Vec<u8>, words: &[u16], field: WireField) -> Result<(), CodecError> {
    write_len(out, words.len(), field)?;
    for &word in words {
        write_u16(out, word);
    }
    Ok(())
}

fn write_optional_beam(out: &mut Vec<u8>, value: Option<Beam>) {
    match value {
        Some(present) => {
            out.push(1);
            write_beam(out, present);
        }
        None => out.push(0),
    }
}

fn write_beam(out: &mut Vec<u8>, beam: Beam) {
    write_u16(out, beam.v);
    write_u16(out, beam.h);
}

fn write_cpu(out: &mut Vec<u8>, cpu: &CpuRegisters) {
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
        write_u16(out, word);
    }
    out.extend_from_slice(&[k, db, p]);
    out.push(mode.tag().byte);
}

fn write_ppu(out: &mut Vec<u8>, ppu: &PpuRegisters) {
    write_ppu_layers(out, ppu);
    write_ppu_windows(out, ppu);
}

fn write_ppu_layers(out: &mut Vec<u8>, ppu: &PpuRegisters) {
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
        ..
    } = ppu;
    out.extend_from_slice(&[inidisp, obsel, bgmode, mosaic]);
    out.extend_from_slice(&bg_sc);
    out.extend_from_slice(&[bg12nba, bg34nba]);
    for &scroll in bg_scroll.as_flattened() {
        write_u16(out, scroll);
    }
    out.push(m7sel);
    for value in m7 {
        out.extend_from_slice(&value.to_le_bytes());
    }
}

fn write_ppu_windows(out: &mut Vec<u8>, ppu: &PpuRegisters) {
    let &PpuRegisters {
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
        ..
    } = ppu;
    out.extend_from_slice(&window_select);
    out.extend_from_slice(&window_positions);
    out.extend_from_slice(&[wbglog, wobjlog]);
    out.extend_from_slice(&screens);
    out.extend_from_slice(&[cgwsel, cgadsub]);
    out.extend_from_slice(&fixed_color);
    out.extend_from_slice(&[setini, nmitimen]);
    write_u16(out, htime);
    write_u16(out, vtime);
    out.extend_from_slice(&[hdmaen, memsel]);
    out.extend_from_slice(dma.as_flattened());
}

pub(crate) struct Reader<'a> {
    pub(crate) rest: &'a [u8],
}

impl Reader<'_> {
    pub(crate) fn finished<T>(&self, value: T) -> Result<T, CodecError> {
        if self.rest.is_empty() {
            Ok(value)
        } else {
            Err(CodecError::Trailing(self.rest.len()))
        }
    }

    fn cut(&mut self) -> Result<Cut, CodecError> {
        match self.u8(WireField::Cut)? {
            0 => {
                let kind = self.tag(WireField::NmiKind, &NmiKind::TAGS)?;
                Ok(Cut::NmiReturn(Nmi {
                    kind,
                    interrupted_pc: self.u32(WireField::InterruptedPc)?,
                    pad_poll: self.tag(WireField::PadPoll, &PadPoll::TAGS)?,
                }))
            }
            1 => Ok(Cut::VblankWithoutNmi),
            2 => Ok(Cut::NmiStillRunning {
                interrupted_pc: self.u32(WireField::InterruptedPc)?,
            }),
            tag => Err(WireField::Cut.bad_tag(tag)),
        }
    }

    fn array<const N: usize>(&mut self, field: WireField) -> Result<[u8; N], CodecError> {
        let (&bytes, rest) = self
            .rest
            .split_first_chunk::<N>()
            .ok_or_else(|| field.truncated())?;
        self.rest = rest;
        Ok(bytes)
    }

    pub(crate) fn magic(&mut self, magic: &[u8]) -> Result<(), CodecError> {
        if self.array::<4>(WireField::Magic)? == magic {
            Ok(())
        } else {
            Err(CodecError::BadMagic)
        }
    }

    pub(crate) fn version(&mut self, version: u8) -> Result<(), CodecError> {
        let found = self.u8(WireField::Version)?;
        if found == version {
            Ok(())
        } else {
            Err(CodecError::BadVersion(found))
        }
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

    pub(crate) fn len(&mut self, field: WireField) -> Result<usize, CodecError> {
        usize::try_from(self.u32(field)?).map_err(|_| field.too_long())
    }

    pub(crate) fn take(&mut self, field: WireField, count: usize) -> Result<&[u8], CodecError> {
        let (head, rest) = self
            .rest
            .split_at_checked(count)
            .ok_or_else(|| field.truncated())?;
        self.rest = rest;
        Ok(head)
    }

    fn seq8(&mut self, field: WireField) -> Result<Vec<u8>, CodecError> {
        let len = self.len(field)?;
        self.take(field, len).map(Vec::from)
    }

    fn seq16(&mut self, field: WireField) -> Result<Vec<u16>, CodecError> {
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

    fn scroll_pair(&mut self, field: WireField) -> Result<[u16; 2], CodecError> {
        Ok([self.u16(field)?, self.u16(field)?])
    }

    fn mode7(&mut self, field: WireField) -> Result<[i16; 6], CodecError> {
        Ok([
            self.i16(field)?,
            self.i16(field)?,
            self.i16(field)?,
            self.i16(field)?,
            self.i16(field)?,
            self.i16(field)?,
        ])
    }

    fn display(&mut self) -> Result<PpuRegisters, CodecError> {
        let field = WireField::Ppu;
        let [inidisp, obsel, bgmode, mosaic] = self.array(field)?;
        let bg_sc = self.array(field)?;
        let [bg12nba, bg34nba] = self.array(field)?;
        let bg_scroll = [
            self.scroll_pair(field)?,
            self.scroll_pair(field)?,
            self.scroll_pair(field)?,
            self.scroll_pair(field)?,
        ];
        let m7sel = self.u8(field)?;
        let m7 = self.mode7(field)?;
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
        let field = WireField::Ppu;
        Ok([
            self.array(field)?,
            self.array(field)?,
            self.array(field)?,
            self.array(field)?,
            self.array(field)?,
            self.array(field)?,
            self.array(field)?,
            self.array(field)?,
        ])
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
