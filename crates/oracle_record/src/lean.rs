use crate::FrameRecord;
use crate::codec::WireField;
use crate::codec::{self, CodecError};

pub const LEAN_HEAD: &str = "# sm-decomp record cache lean 3";
pub const MAGIC: [u8; 4] = *b"SMFL";
pub const VERSION: u8 = 2;
pub const KEY_INTERVAL: usize = 256;

const RUN_HEADER: usize = 8;

#[derive(Clone, Debug, Default)]
pub struct Memories {
    image: Vec<u8>,
    lengths: Option<MemoryLengths>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct MemoryLengths {
    wram: usize,
    vram: usize,
    cgram: usize,
    oam: usize,
    sram: usize,
}

impl MemoryLengths {
    fn of(record: &FrameRecord) -> Self {
        Self {
            wram: record.wram.len(),
            vram: record.vram.len().saturating_mul(2),
            cgram: record.cgram.len().saturating_mul(2),
            oam: record.oam.len(),
            sram: record.sram.len(),
        }
    }

    fn from_reader(reader: &mut Reader) -> Result<Self, CodecError> {
        Ok(Self {
            wram: reader.len(WireField::Lengths)?,
            vram: reader.len(WireField::Lengths)?,
            cgram: reader.len(WireField::Lengths)?,
            oam: reader.len(WireField::Lengths)?,
            sram: reader.len(WireField::Lengths)?,
        })
    }

    const fn wire_order(self) -> [usize; 5] {
        [self.wram, self.vram, self.cgram, self.oam, self.sram]
    }
}

impl core::fmt::Debug for MemoryLengths {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        core::fmt::Debug::fmt(&self.wire_order(), f)
    }
}

#[derive(Clone, Copy)]
pub enum MemoryRecord {
    Keyframe,
    DeltaAllowed,
}

impl MemoryRecord {
    #[must_use]
    pub fn at(position: u64) -> Self {
        match usize::try_from(position) {
            Ok(index) if index.is_multiple_of(KEY_INTERVAL) => Self::Keyframe,
            _ => Self::DeltaAllowed,
        }
    }
}

enum Encoding {
    Whole,
    Delta,
}

pub fn encode(
    record: &FrameRecord,
    memories: &mut Memories,
    policy: MemoryRecord,
    out: &mut Vec<u8>,
) -> Result<(), CodecError> {
    let start = out.len();
    let result = encode_into(record, memories, policy, out);
    if result.is_err() {
        out.truncate(start);
    }
    result
}

fn encode_into(
    record: &FrameRecord,
    memories: &mut Memories,
    policy: MemoryRecord,
    out: &mut Vec<u8>,
) -> Result<(), CodecError> {
    let lengths = MemoryLengths::of(record);
    let encoding = match policy {
        MemoryRecord::DeltaAllowed if memories.lengths == Some(lengths) => Encoding::Delta,
        MemoryRecord::Keyframe | MemoryRecord::DeltaAllowed => Encoding::Whole,
    };
    write_header(record, &encoding, lengths, out)?;
    let mut image = Vec::with_capacity(lengths.wire_order().into_iter().sum());
    image.extend_from_slice(&record.wram);
    image.extend(record.vram.iter().flat_map(|word| word.to_le_bytes()));
    image.extend(record.cgram.iter().flat_map(|colour| colour.to_le_bytes()));
    image.extend_from_slice(&record.oam);
    image.extend_from_slice(&record.sram);
    match encoding {
        Encoding::Delta => write_delta(&memories.image, &image, out)?,
        Encoding::Whole => out.extend_from_slice(&image),
    }
    *memories = Memories {
        image,
        lengths: Some(lengths),
    };
    Ok(())
}

fn write_header(
    record: &FrameRecord,
    encoding: &Encoding,
    lengths: MemoryLengths,
    out: &mut Vec<u8>,
) -> Result<(), CodecError> {
    out.extend_from_slice(&MAGIC);
    out.push(VERSION);
    out.push(match encoding {
        Encoding::Whole => b'W',
        Encoding::Delta => b'D',
    });
    let mut rest_bytes = Vec::new();
    codec::encode_payload(record, codec::Payload::LeanHeader, &mut rest_bytes)?;
    push_len(out, rest_bytes.len(), WireField::Rest)?;
    out.extend_from_slice(&rest_bytes);
    for length in lengths.wire_order() {
        push_len(out, length, WireField::Lengths)?;
    }
    Ok(())
}

fn write_delta(old: &[u8], image: &[u8], out: &mut Vec<u8>) -> Result<(), CodecError> {
    let runs = runs(old, image);
    push_len(out, runs.len(), WireField::Runs)?;
    let mut end = 0;
    for run in runs {
        push_len(out, run.start.saturating_sub(end), WireField::RunGap)?;
        push_len(out, run.len(), WireField::RunLength)?;
        out.extend(image.iter().copied().skip(run.start).take(run.len()));
        end = run.end;
    }
    Ok(())
}

fn push_len(out: &mut Vec<u8>, len: usize, field: WireField) -> Result<(), CodecError> {
    let encoded = u32::try_from(len).map_err(|_| field.too_long())?;
    out.extend_from_slice(&encoded.to_le_bytes());
    Ok(())
}

fn runs(old: &[u8], new: &[u8]) -> Vec<core::ops::Range<usize>> {
    let mut runs: Vec<core::ops::Range<usize>> = Vec::new();
    let changed = old
        .iter()
        .zip(new)
        .enumerate()
        .filter(|(_, (was, is))| was != is)
        .map(|(at, _)| at);
    for at in changed {
        match runs.last_mut() {
            Some(run) if at.saturating_sub(run.end) < RUN_HEADER => run.end = at.saturating_add(1),
            _ => runs.push(at..at.saturating_add(1)),
        }
    }
    runs
}

pub fn decode(bytes: &[u8], memories: &mut Memories) -> Result<FrameRecord, CodecError> {
    let decoded = decode_into(bytes, memories);
    if decoded.is_err() {
        *memories = Memories::default();
    }
    decoded
}

fn decode_into(bytes: &[u8], memories: &mut Memories) -> Result<FrameRecord, CodecError> {
    let mut r = Reader { rest: bytes };
    if r.take(WireField::Magic, MAGIC.len())? != MAGIC {
        return Err(CodecError::BadMagic);
    }
    let [version] = r.array(WireField::Version)?;
    if version != VERSION {
        return Err(CodecError::BadVersion(version));
    }
    let encoding = match r.array(WireField::Kind)? {
        [b'W'] => Encoding::Whole,
        [b'D'] => Encoding::Delta,
        [tag] => return Err(WireField::Kind.bad_tag(tag)),
    };
    let rest_len = r.len(WireField::Rest)?;
    let mut record = codec::decode(r.take(WireField::Rest, rest_len)?)?;
    let lengths = MemoryLengths::from_reader(&mut r)?;
    read_memories(&mut r, memories, &encoding, lengths)?;
    if !r.rest.is_empty() {
        return Err(CodecError::Trailing(r.rest.len()));
    }
    record.restore_image(&memories.image, lengths)?;
    Ok(record)
}

fn read_memories(
    r: &mut Reader<'_>,
    memories: &mut Memories,
    encoding: &Encoding,
    lengths: MemoryLengths,
) -> Result<(), CodecError> {
    if matches!(encoding, Encoding::Delta) {
        if memories.lengths != Some(lengths) {
            return Err(CodecError::NoBase);
        }
        let mut end = 0_usize;
        for _ in 0..r.len(WireField::Runs)? {
            let start = end.saturating_add(r.len(WireField::RunGap)?);
            let length = r.len(WireField::RunLength)?;
            end = start.saturating_add(length);
            let changed = r.take(WireField::Run, length)?;
            memories
                .image
                .get_mut(start..end)
                .ok_or(WireField::Run.too_long())?
                .copy_from_slice(changed);
        }
    } else {
        let total = lengths
            .wire_order()
            .into_iter()
            .try_fold(0_usize, usize::checked_add)
            .ok_or(WireField::Memories.too_long())?;
        memories.image.clear();
        memories
            .image
            .extend_from_slice(r.take(WireField::Memories, total)?);
        memories.lengths = Some(lengths);
    }
    Ok(())
}

impl FrameRecord {
    fn restore_image(&mut self, image: &[u8], lengths: MemoryLengths) -> Result<(), CodecError> {
        let mut reader = Reader { rest: image };
        let MemoryLengths {
            wram,
            vram,
            cgram,
            oam,
            sram,
        } = lengths;
        self.wram = Box::from(reader.take(WireField::Wram, wram)?);
        self.vram = words(reader.take(WireField::Vram, vram)?, WireField::Vram)?;
        self.cgram = words(reader.take(WireField::Cgram, cgram)?, WireField::Cgram)?;
        self.oam = Box::from(reader.take(WireField::Oam, oam)?);
        self.sram = Box::from(reader.take(WireField::Sram, sram)?);
        Ok(())
    }
}

fn words(bytes: &[u8], field: WireField) -> Result<Box<[u16]>, CodecError> {
    let (pairs, odd) = bytes.as_chunks::<2>();
    if odd.is_empty() {
        Ok(pairs.iter().map(|&pair| u16::from_le_bytes(pair)).collect())
    } else {
        Err(field.truncated())
    }
}

struct Reader<'a> {
    rest: &'a [u8],
}

impl<'a> Reader<'a> {
    fn take(&mut self, field: WireField, count: usize) -> Result<&'a [u8], CodecError> {
        let (head, rest) = self
            .rest
            .split_at_checked(count)
            .ok_or_else(|| field.truncated())?;
        self.rest = rest;
        Ok(head)
    }

    fn array<const N: usize>(&mut self, field: WireField) -> Result<[u8; N], CodecError> {
        let (head, rest) = self
            .rest
            .split_first_chunk::<N>()
            .ok_or_else(|| field.truncated())?;
        self.rest = rest;
        Ok(*head)
    }

    fn len(&mut self, field: WireField) -> Result<usize, CodecError> {
        usize::try_from(u32::from_le_bytes(self.array(field)?)).map_err(|_| field.too_long())
    }
}

#[cfg(test)]
mod tests;
