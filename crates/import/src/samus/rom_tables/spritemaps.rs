use std::collections::BTreeSet;

use super::POSE_COUNT;
use super::records::spritemap::{PoseHalves, PositionOffsets, SamusSpritemaps, SpritemapIndex};
use crate::reader::{Reader, Refused};
use crate::rom::{Lorom, RomAddress};

const BANK: u8 = 0x92;
const SPRITEMAP_POINTERS: RomAddress = RomAddress::new(BANK, 0x808D);
const SPRITEMAP_COUNT: usize = 0x830;
const TOP_HALVES: RomAddress = RomAddress::new(BANK, 0x9263);
const BOTTOM_HALVES: RomAddress = RomAddress::new(BANK, 0x945D);
const LANDING_OFFSETS: RomAddress = RomAddress::new(0x90, 0x8D28);
const TRANSITION_OFFSETS: RomAddress = RomAddress::new(0x90, 0x8D80);
const DRAINED_OFFSETS: RomAddress = RomAddress::new(0x90, 0x8DEF);
pub(in crate::samus) fn load(rom: Lorom<'_>) -> Result<SamusSpritemaps, Refused> {
    let read = Reader::new(rom, "Samus spritemap pointers");
    let indices = |name, address| -> Result<Vec<SpritemapIndex>, Refused> {
        Ok(read
            .record(name)
            .words(address, usize::from(POSE_COUNT))?
            .into_iter()
            .map(SpritemapIndex)
            .collect())
    };
    let top = indices("Samus top half spritemap indices", TOP_HALVES)?;
    let bottom = indices("Samus bottom half spritemap indices", BOTTOM_HALVES)?;
    let raw = read.words(SPRITEMAP_POINTERS, SPRITEMAP_COUNT)?;
    let targets = Vec::from_iter(
        raw.iter()
            .copied()
            .filter(|&pointer| pointer != 0)
            .collect::<BTreeSet<u16>>(),
    );
    let sprites = read.record("Samus spritemap");
    let maps = targets
        .iter()
        .map(|&pointer| sprites.spritemap(RomAddress::new(BANK, pointer)))
        .collect::<Result<Vec<data::spritemap::Spritemap>, Refused>>()?;
    let pointers = raw
        .iter()
        .map(|pointer| targets.binary_search(pointer).ok())
        .collect();
    Ok(SamusSpritemaps::new(
        PoseHalves { top, bottom },
        pointers,
        maps,
        position_offsets(read)?,
    ))
}

fn position_offsets(read: Reader<'_>) -> Result<PositionOffsets, Refused> {
    Ok(PositionOffsets {
        landing: read
            .record("Samus landing offsets")
            .array(LANDING_OFFSETS)?,
        transition: read
            .record("Samus transition offsets")
            .array(TRANSITION_OFFSETS)?
            .map(|byte| i8::from_le_bytes([byte])),
        drained: read
            .record("Samus drained offsets")
            .array(DRAINED_OFFSETS)?
            .map(|byte| i8::from_le_bytes([byte])),
    })
}

#[cfg(test)]
mod tests;
