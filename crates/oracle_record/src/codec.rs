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
    w.seq8(payload.stored(&record.wram), "wram")?;
    w.seq16(payload.stored(&record.vram), "vram")?;
    w.seq16(payload.stored(&record.cgram), "cgram")?;
    w.seq8(payload.stored(&record.oam), "oam")?;
    w.seq8(payload.stored(&record.sram), "sram")?;
    w.ppu(&record.ppu);
    w.len(record.apu_log.len(), "apu_log")?;
    for access in &record.apu_log {
        w.u8(access.kind.tag().byte);
        w.u8(access.port);
        w.u8(access.value);
    }
    let hits = payload.stored(&record.hits);
    w.len(hits.len(), "hits")?;
    for hit in hits {
        w.u32(hit.pc);
        w.beam(hit.beam);
        w.bytes(&hit.peek);
    }
    Ok(())
}

pub fn decode(bytes: &[u8]) -> Result<FrameRecord, CodecError> {
    let mut r = Reader { rest: bytes };
    if r.array::<4>("magic")? != MAGIC {
        return Err(CodecError::BadMagic);
    }
    let version = r.u8("version")?;
    if version != VERSION {
        return Err(CodecError::BadVersion(version));
    }
    let index = r.u64("index")?;
    let video_frame = r.u32("video_frame")?;
    let pad = Pad(r.u16("pad")?);
    let cut = match r.u8("cut")? {
        0 => {
            let kind = r.tag("nmi kind", &NmiKind::TAGS)?;
            Cut::NmiReturn(Nmi {
                kind,
                interrupted_pc: r.u32("interrupted_pc")?,
                pad_poll: r.tag("pad poll", &PadPoll::TAGS)?,
            })
        }
        1 => Cut::VblankWithoutNmi,
        2 => Cut::NmiStillRunning {
            interrupted_pc: r.u32("interrupted_pc")?,
        },
        tag => return Err(CodecError::BadTag { field: "cut", tag }),
    };
    let joypad_reads = r.u32("joypad_reads")?;
    let wait_entry = r.option("wait_entry", Reader::beam)?;
    let scan = r.tag("scan", &ScanHeight::TAGS)?;
    let cpu = r.cpu()?;
    let wram = r.seq8("wram")?;
    let vram = r.seq16("vram")?;
    let cgram = r.seq16("cgram")?;
    let oam = r.seq8("oam")?;
    let sram = r.seq8("sram")?;
    let ppu = r.ppu()?;
    let apu_log = r.list("apu_log", Reader::apu_access)?;
    let hits = r.list("hits", Reader::hit)?;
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

    fn len(&mut self, len: usize, field: &'static str) -> Result<(), CodecError> {
        self.u32(u32::try_from(len).map_err(|_| CodecError::TooLong(field))?);
        Ok(())
    }

    fn seq8(&mut self, bytes: &[u8], field: &'static str) -> Result<(), CodecError> {
        self.len(bytes.len(), field)?;
        self.bytes(bytes);
        Ok(())
    }

    fn seq16(&mut self, words: &[u16], field: &'static str) -> Result<(), CodecError> {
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
    fn array<const N: usize>(&mut self, field: &'static str) -> Result<[u8; N], CodecError> {
        let (head, rest) = self
            .rest
            .split_first_chunk::<N>()
            .ok_or(CodecError::Truncated(field))?;
        self.rest = rest;
        Ok(*head)
    }

    pub(crate) fn u8(&mut self, field: &'static str) -> Result<u8, CodecError> {
        self.array::<1>(field).map(u8::from_le_bytes)
    }

    pub(crate) fn tag<T: Copy>(
        &mut self,
        field: &'static str,
        variants: &[crate::Tagged<T>],
    ) -> Result<T, CodecError> {
        let tag = self.u8(field)?;
        crate::tagged(tag, variants).ok_or(CodecError::BadTag { field, tag })
    }

    pub(crate) fn u16(&mut self, field: &'static str) -> Result<u16, CodecError> {
        self.array(field).map(u16::from_le_bytes)
    }

    fn i16(&mut self, field: &'static str) -> Result<i16, CodecError> {
        self.array(field).map(i16::from_le_bytes)
    }

    pub(crate) fn u32(&mut self, field: &'static str) -> Result<u32, CodecError> {
        self.array(field).map(u32::from_le_bytes)
    }

    fn u64(&mut self, field: &'static str) -> Result<u64, CodecError> {
        self.array(field).map(u64::from_le_bytes)
    }

    fn len(&mut self, field: &'static str) -> Result<usize, CodecError> {
        usize::try_from(self.u32(field)?).map_err(|_| CodecError::TooLong(field))
    }

    fn take(&mut self, field: &'static str, count: usize) -> Result<&[u8], CodecError> {
        let (head, rest) = self
            .rest
            .split_at_checked(count)
            .ok_or(CodecError::Truncated(field))?;
        self.rest = rest;
        Ok(head)
    }

    fn seq8(&mut self, field: &'static str) -> Result<Box<[u8]>, CodecError> {
        let len = self.len(field)?;
        self.take(field, len).map(Box::from)
    }

    fn seq16(&mut self, field: &'static str) -> Result<Box<[u16]>, CodecError> {
        let len = self.len(field)?;
        let bytes = len.checked_mul(2).ok_or(CodecError::TooLong(field))?;
        let (words, _) = self.take(field, bytes)?.as_chunks::<2>();
        Ok(words.iter().map(|&pair| u16::from_le_bytes(pair)).collect())
    }

    fn list<T>(
        &mut self,
        field: &'static str,
        mut item: impl FnMut(&mut Self) -> Result<T, CodecError>,
    ) -> Result<Vec<T>, CodecError> {
        let len = self.len(field)?;
        (0..len).map(|_| item(self)).collect()
    }

    fn option<T>(
        &mut self,
        field: &'static str,
        read: impl FnOnce(&mut Self) -> Result<T, CodecError>,
    ) -> Result<Option<T>, CodecError> {
        match self.u8(field)? {
            0 => Ok(None),
            1 => read(self).map(Some),
            tag => Err(CodecError::BadTag { field, tag }),
        }
    }

    fn apu_access(&mut self) -> Result<ApuAccess, CodecError> {
        let kind = self.tag("apu kind", &ApuAccessKind::TAGS)?;
        let port = self.u8("apu port")?;
        if port > 3 {
            return Err(CodecError::BadTag {
                field: "apu port",
                tag: port,
            });
        }
        Ok(ApuAccess {
            kind,
            port,
            value: self.u8("apu value")?,
        })
    }

    fn hit(&mut self) -> Result<Hit, CodecError> {
        Ok(Hit {
            pc: self.u32("hit pc")?,
            beam: self.beam()?,
            peek: self.array("hit peek")?,
        })
    }

    pub(crate) fn beam(&mut self) -> Result<Beam, CodecError> {
        Ok(Beam {
            v: self.u16("beam v")?,
            h: self.u16("beam h")?,
        })
    }

    pub(crate) fn cpu(&mut self) -> Result<CpuRegisters, CodecError> {
        Ok(CpuRegisters {
            a: self.u16("cpu a")?,
            x: self.u16("cpu x")?,
            y: self.u16("cpu y")?,
            s: self.u16("cpu s")?,
            pc: self.u16("cpu pc")?,
            d: self.u16("cpu d")?,
            k: self.u8("cpu k")?,
            db: self.u8("cpu db")?,
            p: self.u8("cpu p")?,
            mode: self.tag("cpu mode", &CpuMode::TAGS)?,
        })
    }

    fn display(&mut self) -> Result<PpuRegisters, CodecError> {
        let field = "ppu";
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
            *channel = self.array("ppu")?;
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
            nmitimen: self.u8("ppu")?,
            htime: self.u16("ppu")?,
            vtime: self.u16("ppu")?,
            hdmaen: self.u8("ppu")?,
            memsel: self.u8("ppu")?,
            dma: self.dma()?,
            ..display
        })
    }
}

#[cfg(test)]
mod tests;
