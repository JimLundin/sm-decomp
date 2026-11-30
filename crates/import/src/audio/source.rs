use std::collections::BTreeMap;
use std::ops::Range;

use crate::reader::{Reader as RomReader, Refused, Why};
use crate::rom::RomAddress;
use data::assets::audio::{Envelope, Instrument, SampleId, SampleSource, TimbreId};
use sha2::{Digest as _, Sha256};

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

/// Borrow the block ranges in ROM. No writable audio memory or driver image is built.
pub(super) struct Upload<'rom>(Vec<Region<'rom>>);

impl<'rom> Upload<'rom> {
    pub(super) fn read(read: RomReader<'rom>, pointer: RomAddress) -> Result<Self, Refused> {
        let address = crate::rom::address_from_long(read.array(pointer)?);
        Self::parse(read.tail(address)?).map_err(|_| read.refused(Why::Layout))
    }

    pub(super) fn parse(mut bytes: &'rom [u8]) -> Result<Self, Refused> {
        let mut blocks: Vec<Region<'_>> = Vec::new();
        loop {
            let ([lo, hi, dest_lo, dest_hi], tail) =
                bytes.split_first_chunk::<4>().ok_or_else(upload_fault)?;
            let count = usize::from(u16::from_le_bytes([*lo, *hi]));
            if count == 0 {
                return Ok(Self(blocks));
            }
            let start = usize::from(u16::from_le_bytes([*dest_lo, *dest_hi]));
            let end = start.saturating_add(count);
            if end > 0x1_0000
                || blocks
                    .iter()
                    .any(|block| block.start < end && block.end() > start)
            {
                return Err(upload_fault());
            }
            let (payload, rest) = tail.split_at_checked(count).ok_or_else(upload_fault)?;
            blocks.push(Region {
                start,
                bytes: payload,
            });
            bytes = rest;
        }
    }

    pub(super) fn slice(&self, range: Range<usize>) -> Result<Region<'rom>, Refused> {
        self.0
            .iter()
            .find_map(|block| block.bounded(range.clone()))
            .ok_or_else(pointer_fault)
    }

    pub(super) fn overlaps(&self, range: &Range<usize>) -> bool {
        self.0
            .iter()
            .any(|block| block.start < range.end && range.start < block.end())
    }

    pub(super) fn block(&self, start: usize) -> Result<Region<'rom>, Refused> {
        self.0
            .iter()
            .find(|block| block.start == start)
            .copied()
            .ok_or_else(pointer_fault)
    }
}

pub(super) struct Resources<'rom, 'source> {
    common: &'source Upload<'rom>,
    area: &'source Upload<'rom>,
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

impl<'rom, 'source> Resources<'rom, 'source> {
    pub(super) const fn new(common: &'source Upload<'rom>, area: &'source Upload<'rom>) -> Self {
        Self {
            common,
            area,
            timbres: BTreeMap::new(),
            sample_ids: BTreeMap::new(),
            instruments: Vec::new(),
            samples: Vec::new(),
        }
    }

    pub(super) fn instrument(&mut self, index: u8) -> Result<TimbreId, Refused> {
        if let Some(&id) = self.timbres.get(&index) {
            return Ok(id);
        }
        let at = entry::<INSTRUMENT_ENTRY>(INSTRUMENTS, DIRECTORY, index)?;
        let [sample, attack_decay, sustain, gain, scale_hi, scale_lo] = self.read(at)?;
        if sample & 0x80 != 0 {
            return Err(resource_fault());
        }
        let sample = self.sample(sample)?;
        let pitch_scale = u16::from_be_bytes([scale_hi, scale_lo]);
        let envelope = Envelope {
            attack_decay,
            sustain,
            gain,
        };
        let id = TimbreId(u16::try_from(self.instruments.len()).map_err(|_| resource_fault())?);
        self.instruments.push(Instrument {
            sample,
            envelope,
            pitch_scale,
        });
        self.timbres.insert(index, id);
        Ok(id)
    }

    fn sample(&mut self, index: u8) -> Result<SampleId, Refused> {
        if let Some(&id) = self.sample_ids.get(&index) {
            return Ok(id);
        }
        let at = entry::<SAMPLE_ENTRY>(DIRECTORY, SAMPLE_DATA, index)?;
        let [start_lo, start_hi, loop_lo, loop_hi] = self.read(at)?;
        let start = usize::from(u16::from_le_bytes([start_lo, start_hi]));
        let loop_at = usize::from(u16::from_le_bytes([loop_lo, loop_hi]));
        if start < SAMPLE_DATA {
            return Err(resource_fault());
        }
        let sample = self.sample_bounds(start, loop_at)?;
        let id = SampleId(u16::try_from(self.samples.len()).map_err(|_| resource_fault())?);
        self.samples.push(sample);
        self.sample_ids.insert(index, id);
        Ok(id)
    }

    fn sample_bounds(&self, start: usize, loop_at: usize) -> Result<SampleSource, Refused> {
        let mut frames = 0_u32;
        let mut cursor = start;
        let mut loop_from = None;
        loop {
            let [header, ..] = self.read::<BLOCK_BYTES>(cursor)?;
            if cursor == loop_at {
                loop_from = Some(frames);
            }
            frames = frames.saturating_add(FRAMES_PER_BLOCK);
            if header & 1 != 0 {
                let loop_from = if header & 2 == 0 {
                    None
                } else {
                    Some(loop_from.ok_or_else(resource_fault)?)
                };
                let bytes = self
                    .source(start..cursor.saturating_add(BLOCK_BYTES))?
                    .bytes;
                return Ok(SampleSource {
                    frames,
                    loop_from,
                    source_sha256: Sha256::digest(bytes).into(),
                });
            }
            cursor = cursor.saturating_add(BLOCK_BYTES);
        }
    }

    fn read<const N: usize>(&self, at: usize) -> Result<[u8; N], Refused> {
        self.source(at..at.saturating_add(N))?
            .bytes
            .try_into()
            .map_err(|_| resource_fault())
    }

    fn source(&self, range: Range<usize>) -> Result<Region<'rom>, Refused> {
        // A record must come wholly from one upload, with area data taking precedence.
        let at = range.start;
        if let Some(block) = self
            .area
            .0
            .iter()
            .find(|block| block.start <= at && at < block.end())
        {
            return block.bounded(range).ok_or_else(resource_fault);
        }
        if self
            .area
            .0
            .iter()
            .any(|block| block.start > at && block.start < range.end)
        {
            return Err(resource_fault());
        }
        self.common.slice(range).map_err(|_| resource_fault())
    }
}

fn entry<const N: usize>(base: usize, end: usize, index: u8) -> Result<usize, Refused> {
    let at = base.saturating_add(usize::from(index).saturating_mul(N));
    (at.saturating_add(N) <= end)
        .then_some(at)
        .ok_or_else(resource_fault)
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
