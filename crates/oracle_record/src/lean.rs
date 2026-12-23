use crate::FrameRecord;
use crate::codec::{self, CodecError};

pub const LEAN_HEAD: &str = "# sm-decomp record cache lean 3";
pub const MAGIC: [u8; 4] = *b"SMFL";
pub const VERSION: u8 = 2;
pub const KEY_INTERVAL: usize = 256;

const RUN_HEADER: usize = 8;

#[derive(Clone, Debug, Default)]
pub struct Memories {
    image: Vec<u8>,
    lengths: Option<[usize; 5]>,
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
    let lengths = [
        record.wram.len(),
        record.vram.len().saturating_mul(2),
        record.cgram.len().saturating_mul(2),
        record.oam.len(),
        record.sram.len(),
    ];
    let encoding = match policy {
        MemoryRecord::DeltaAllowed if memories.lengths == Some(lengths) => Encoding::Delta,
        MemoryRecord::Keyframe | MemoryRecord::DeltaAllowed => Encoding::Whole,
    };
    write_header(record, &encoding, lengths, out)?;
    let mut image = Vec::with_capacity(lengths.iter().sum());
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
    lengths: [usize; 5],
    out: &mut Vec<u8>,
) -> Result<(), CodecError> {
    out.extend_from_slice(&MAGIC);
    out.push(VERSION);
    out.push(match encoding {
        Encoding::Whole => b'W',
        Encoding::Delta => b'D',
    });
    let rest = FrameRecord {
        wram: Box::default(),
        vram: Box::default(),
        cgram: Box::default(),
        oam: Box::default(),
        sram: Box::default(),
        hits: Vec::new(),
        ..record.clone()
    };
    let mut rest_bytes = Vec::new();
    codec::encode(&rest, &mut rest_bytes)?;
    push_len(out, rest_bytes.len(), "rest")?;
    out.extend_from_slice(&rest_bytes);
    for length in lengths {
        push_len(out, length, "lengths")?;
    }
    Ok(())
}

fn write_delta(old: &[u8], image: &[u8], out: &mut Vec<u8>) -> Result<(), CodecError> {
    let runs = runs(old, image);
    push_len(out, runs.len(), "runs")?;
    let mut end = 0;
    for run in runs {
        push_len(out, run.start.saturating_sub(end), "run gap")?;
        push_len(out, run.len(), "run length")?;
        out.extend(image.iter().copied().skip(run.start).take(run.len()));
        end = run.end;
    }
    Ok(())
}

fn push_len(out: &mut Vec<u8>, len: usize, field: &'static str) -> Result<(), CodecError> {
    let encoded = u32::try_from(len).map_err(|_| CodecError::TooLong(field))?;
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
    if r.take("magic", MAGIC.len())? != MAGIC {
        return Err(CodecError::BadMagic);
    }
    let [version] = r.array("version")?;
    if version != VERSION {
        return Err(CodecError::BadVersion(version));
    }
    let encoding = match r.array("kind")? {
        [b'W'] => Encoding::Whole,
        [b'D'] => Encoding::Delta,
        [tag] => return Err(CodecError::BadTag { field: "kind", tag }),
    };
    let rest_len = r.len("rest")?;
    let mut record = codec::decode(r.take("rest", rest_len)?)?;
    let mut lengths = [0; 5];
    for length in &mut lengths {
        *length = r.len("lengths")?;
    }
    read_memories(&mut r, memories, &encoding, lengths)?;
    if !r.rest.is_empty() {
        return Err(CodecError::Trailing(r.rest.len()));
    }
    restore_image(&mut record, &memories.image, lengths)?;
    Ok(record)
}

fn read_memories(
    r: &mut Reader<'_>,
    memories: &mut Memories,
    encoding: &Encoding,
    lengths: [usize; 5],
) -> Result<(), CodecError> {
    if matches!(encoding, Encoding::Delta) {
        if memories.lengths != Some(lengths) {
            return Err(CodecError::NoBase);
        }
        let mut end = 0_usize;
        for _ in 0..r.len("runs")? {
            let start = end.saturating_add(r.len("run gap")?);
            let length = r.len("run length")?;
            end = start.saturating_add(length);
            let changed = r.take("run", length)?;
            memories
                .image
                .get_mut(start..end)
                .ok_or(CodecError::TooLong("run"))?
                .copy_from_slice(changed);
        }
    } else {
        let total = lengths
            .iter()
            .try_fold(0_usize, |total, &length| total.checked_add(length))
            .ok_or(CodecError::TooLong("memories"))?;
        memories.image.clear();
        memories.image.extend_from_slice(r.take("memories", total)?);
        memories.lengths = Some(lengths);
    }
    Ok(())
}

fn restore_image(
    record: &mut FrameRecord,
    mut image: &[u8],
    lengths: [usize; 5],
) -> Result<(), CodecError> {
    let mut part = |length: usize, field: &'static str| {
        let (head, rest) = image
            .split_at_checked(length)
            .ok_or(CodecError::Truncated(field))?;
        image = rest;
        Ok::<_, CodecError>(head)
    };
    let [wram, vram, cgram, oam, sram] = lengths;
    record.wram = Box::from(part(wram, "wram")?);
    record.vram = words(part(vram, "vram")?, "vram")?;
    record.cgram = words(part(cgram, "cgram")?, "cgram")?;
    record.oam = Box::from(part(oam, "oam")?);
    record.sram = Box::from(part(sram, "sram")?);
    Ok(())
}

fn words(bytes: &[u8], field: &'static str) -> Result<Box<[u16]>, CodecError> {
    let (pairs, odd) = bytes.as_chunks::<2>();
    if !odd.is_empty() {
        return Err(CodecError::Truncated(field));
    }
    Ok(pairs.iter().map(|&pair| u16::from_le_bytes(pair)).collect())
}

struct Reader<'a> {
    rest: &'a [u8],
}

impl<'a> Reader<'a> {
    fn take(&mut self, field: &'static str, count: usize) -> Result<&'a [u8], CodecError> {
        let (head, rest) = self
            .rest
            .split_at_checked(count)
            .ok_or(CodecError::Truncated(field))?;
        self.rest = rest;
        Ok(head)
    }

    fn array<const N: usize>(&mut self, field: &'static str) -> Result<[u8; N], CodecError> {
        let (head, rest) = self
            .rest
            .split_first_chunk::<N>()
            .ok_or(CodecError::Truncated(field))?;
        self.rest = rest;
        Ok(*head)
    }

    fn len(&mut self, field: &'static str) -> Result<usize, CodecError> {
        usize::try_from(u32::from_le_bytes(self.array(field)?))
            .map_err(|_| CodecError::TooLong(field))
    }
}

#[cfg(test)]
mod tests;
