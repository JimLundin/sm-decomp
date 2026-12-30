use std::collections::BTreeMap;
use std::ops::Range;

use crate::reader::{Refused, Why};
use crate::rom::RomAddress;
use data::assets::audio::{Envelope, Instrument, SampleId, SampleSource, TimbreId};
use sha2::{Digest, Sha256};

#[derive(Clone, Copy)]
pub(super) struct Region<'rom> {
    pub(super) start: usize,
    bytes: &'rom [u8],
}

impl Region<'_> {
    pub(super) fn get<const N: usize>(self, at: usize) -> Result<[u8; N], Refused> {
        self.slice(at..at.saturating_add(N))?
            .bytes
            .try_into()
            .map_err(|_| pointer_fault())
    }

    pub(super) fn offset(self, at: usize) -> Result<usize, Refused> {
        Ok(usize::from(u16::from_le_bytes(self.get(at)?)))
    }

    pub(super) fn slice(self, range: Range<usize>) -> Result<Self, Refused> {
        self.bounded(range).ok_or_else(pointer_fault)
    }

    fn bounded(self, range: Range<usize>) -> Option<Self> {
        let start = range.start.checked_sub(self.start)?;
        let end = range.end.checked_sub(self.start)?;
        let bytes = self.bytes.get(start..end)?;
        Some(Self {
            start: range.start,
            bytes,
        })
    }

    pub(super) const fn end(self) -> usize {
        self.start.saturating_add(self.bytes.len())
    }
}

pub(super) struct Reader<'rom> {
    pub(super) region: Region<'rom>,
    pub(super) at: usize,
}

impl Reader<'_> {
    pub(super) fn take<const N: usize>(&mut self) -> Result<[u8; N], Refused> {
        let value = self.region.get(self.at)?;
        self.at = self.at.saturating_add(N);
        Ok(value)
    }
}

pub(super) struct Upload<'rom> {
    blocks: Vec<Region<'rom>>,
}

impl Upload<'_> {
    pub(super) fn read(
        read: crate::reader::Reader<'_>,
        pointer: RomAddress,
    ) -> Result<Upload<'_>, Refused> {
        let address = crate::rom::address_from_long(read.array(pointer)?);
        Upload::parse(read.tail(address)?).map_err(|_| read.refused(Why::Layout))
    }

    pub(super) fn parse(bytes: &[u8]) -> Result<Upload<'_>, Refused> {
        let mut upload = Upload { blocks: Vec::new() };
        let mut unread = Some(bytes);
        while let Some(rest) = unread {
            unread = append(&mut upload, rest)?;
        }
        Ok(upload)
    }
}

fn append<'rom>(
    upload: &mut Upload<'rom>,
    bytes: &'rom [u8],
) -> Result<Option<&'rom [u8]>, Refused> {
    let (&[lo, hi, dest_lo, dest_hi], tail) =
        bytes.split_first_chunk::<4>().ok_or_else(upload_fault)?;
    let count = usize::from(u16::from_le_bytes([lo, hi]));
    if count == 0 {
        return Ok(None);
    }
    let start = usize::from(u16::from_le_bytes([dest_lo, dest_hi]));
    let end = start.saturating_add(count);
    if end > 0x1_0000 || upload.has_block_overlap(&(start..end)) {
        Err(upload_fault())
    } else {
        let (chunk, rest) = tail.split_at_checked(count).ok_or_else(upload_fault)?;
        upload.blocks.push(Region {
            start,
            bytes: chunk,
        });
        Ok(Some(rest))
    }
}

impl Upload<'_> {
    pub(super) fn slice(&self, range: Range<usize>) -> Result<Region<'_>, Refused> {
        self.blocks
            .iter()
            .find_map(|block| block.bounded(range.clone()))
            .ok_or_else(pointer_fault)
    }

    pub(super) fn has_block_overlap(&self, range: &Range<usize>) -> bool {
        self.blocks
            .iter()
            .any(|block| block.start < range.end && range.start < block.end())
    }

    pub(super) fn block(&self, start: usize) -> Result<Region<'_>, Refused> {
        self.blocks
            .iter()
            .find(|block| block.start == start)
            .copied()
            .ok_or_else(pointer_fault)
    }
}

pub(super) struct Resources<'source> {
    common: &'source Upload<'source>,
    area: &'source Upload<'source>,
    timbres: BTreeMap<u8, TimbreId>,
    sample_ids: BTreeMap<u8, SampleId>,
    pub(super) instruments: Vec<Instrument>,
    pub(super) samples: Vec<SampleSource>,
}

const INSTRUMENTS: usize = 0x6c00;
const DIRECTORY: usize = 0x6d00;
const SAMPLE_DATA: usize = 0x6e00;
const SAMPLE_ENTRY: usize = 4;
const INSTRUMENT_ENTRY: usize = 6;
const BLOCK_BYTES: usize = 9;
const FRAMES_PER_BLOCK: u32 = 16;

impl Resources<'_> {
    pub(super) const fn new<'source>(
        common: &'source Upload<'source>,
        area: &'source Upload<'source>,
    ) -> Resources<'source> {
        Resources {
            common,
            area,
            timbres: BTreeMap::new(),
            sample_ids: BTreeMap::new(),
            instruments: Vec::new(),
            samples: Vec::new(),
        }
    }

    pub(super) fn instrument(&mut self, index: u8) -> Result<TimbreId, Refused> {
        match self.timbres.get(&index) {
            Some(&id) => Ok(id),
            None => self.new_instrument(index),
        }
    }

    fn new_instrument(&mut self, index: u8) -> Result<TimbreId, Refused> {
        let at = entry(INSTRUMENTS, DIRECTORY, index, INSTRUMENT_ENTRY)?;
        let [sample, attack_decay, sustain, gain, scale_hi, scale_lo] = self.read(at)?;
        if sample & 0x80 != 0 {
            Err(resource_fault())
        } else {
            let decoded = self.sample(sample)?;
            let pitch_scale = u16::from_be_bytes([scale_hi, scale_lo]);
            let envelope = Envelope {
                attack_decay,
                sustain,
                gain,
            };
            let id = TimbreId(u16::try_from(self.instruments.len()).map_err(|_| resource_fault())?);
            self.instruments.push(Instrument {
                sample: decoded,
                envelope,
                pitch_scale,
            });
            let _ = self.timbres.insert(index, id);
            Ok(id)
        }
    }

    fn sample(&mut self, index: u8) -> Result<SampleId, Refused> {
        match self.sample_ids.get(&index) {
            Some(&id) => Ok(id),
            None => self.new_sample(index),
        }
    }

    fn new_sample(&mut self, index: u8) -> Result<SampleId, Refused> {
        let at = entry(DIRECTORY, SAMPLE_DATA, index, SAMPLE_ENTRY)?;
        let [start_lo, start_hi, loop_lo, loop_hi] = self.read(at)?;
        let start = usize::from(u16::from_le_bytes([start_lo, start_hi]));
        let loop_at = usize::from(u16::from_le_bytes([loop_lo, loop_hi]));
        if start < SAMPLE_DATA {
            Err(resource_fault())
        } else {
            let sample = sample_bounds(self, start, loop_at)?;
            let id = SampleId(u16::try_from(self.samples.len()).map_err(|_| resource_fault())?);
            self.samples.push(sample);
            let _ = self.sample_ids.insert(index, id);
            Ok(id)
        }
    }

    fn read<const N: usize>(&self, at: usize) -> Result<[u8; N], Refused> {
        self.source(at..at.saturating_add(N))?
            .bytes
            .try_into()
            .map_err(|_| resource_fault())
    }

    fn source(&self, range: Range<usize>) -> Result<Region<'_>, Refused> {
        let at = range.start;
        match self
            .area
            .blocks
            .iter()
            .find(|block| block.start <= at && at < block.end())
        {
            Some(block) => block.bounded(range).ok_or_else(resource_fault),
            None => self.common_source(range),
        }
    }

    fn common_source(&self, range: Range<usize>) -> Result<Region<'_>, Refused> {
        let at = range.start;
        if self
            .area
            .blocks
            .iter()
            .any(|block| block.start > at && block.start < range.end)
        {
            Err(resource_fault())
        } else {
            self.common.slice(range).map_err(|_| resource_fault())
        }
    }
}

struct SampleCursor {
    frames: u32,
    next: usize,
    loop_frame: Option<u32>,
}

impl SampleCursor {
    const fn start(at: usize) -> Self {
        Self {
            frames: 0,
            next: at,
            loop_frame: None,
        }
    }

    const fn step(&mut self, loop_at: usize) {
        if self.next == loop_at {
            self.loop_frame = Some(self.frames);
        }
        self.frames = self.frames.saturating_add(FRAMES_PER_BLOCK);
        self.next = self.next.saturating_add(BLOCK_BYTES);
    }

    fn loop_start(&self, ending: u8) -> Result<Option<u32>, Refused> {
        if ending & 2 == 0 {
            Ok(None)
        } else {
            self.loop_frame.map(Some).ok_or_else(resource_fault)
        }
    }
}

fn sample_bounds(
    resources: &Resources<'_>,
    start: usize,
    loop_at: usize,
) -> Result<SampleSource, Refused> {
    let mut cursor = SampleCursor::start(start);
    let ending = loop {
        let [header, ..] = resources.read::<BLOCK_BYTES>(cursor.next)?;
        cursor.step(loop_at);
        if header & 1 != 0 {
            break header;
        }
    };
    let loop_from = cursor.loop_start(ending)?;
    let bytes = resources.source(start..cursor.next)?.bytes;
    Ok(SampleSource {
        frames: cursor.frames,
        loop_from,
        source_sha256: Sha256::digest(bytes).into(),
    })
}

fn entry(base: usize, end: usize, index: u8, width: usize) -> Result<usize, Refused> {
    let at = base.saturating_add(usize::from(index).saturating_mul(width));
    if at.saturating_add(width) > end {
        Err(resource_fault())
    } else {
        Ok(at)
    }
}

#[cfg(test)]
mod tests;

fn pointer_fault() -> Refused {
    Refused::new("audio upload pointer", Why::Unknown)
}

fn upload_fault() -> Refused {
    Refused::new("audio upload", Why::Layout)
}

fn resource_fault() -> Refused {
    Refused::new("audio instrument or sample", Why::Layout)
}
