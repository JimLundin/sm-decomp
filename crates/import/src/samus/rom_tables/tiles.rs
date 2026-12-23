use super::POSE_COUNT;
use super::animation::reached;
use super::records::Poses;
use super::records::animation::{AnimationDelays, DelayList};
use super::records::tiles::{FrameTiles, SamusTiles, TileDefinition, TileDefinitionId};
use crate::reader::{Reader, Refused, Why};
use crate::rom::{Lorom, RomAddress};
use data::dma::{Graphics, GraphicsRef};
use data::pose::PoseId;

const BANK_BYTES: usize = 0x8000;
const ROM_HALF: u16 = 0x8000;

const BANK: u8 = 0x92;
const ANIMATION_DEFINITIONS: RomAddress = RomAddress::new(BANK, 0xD94E);
const TOP_LISTS: RomAddress = RomAddress::new(BANK, 0xD91E);
const BOTTOM_LISTS: RomAddress = RomAddress::new(BANK, 0xD938);
const FRAME_BYTES: usize = 4;
const DEFINITION_BYTES: usize = 7;
const NO_BOTTOM: u8 = 0xFF;
pub const GRAPHICS_BANKS: std::ops::RangeInclusive<u8> = 0x9B..=0x9F;

struct FramePointers {
    top: u16,
    bottom: Option<u16>,
}

fn readable_pointers(read: Reader<'_>, first: u16, frame: usize) -> Option<FramePointers> {
    let pointers = frame_pointers(read, first, frame).ok()?;
    let _ = read
        .bytes(RomAddress::new(BANK, pointers.top), DEFINITION_BYTES)
        .ok()?;
    if let Some(lower) = pointers.bottom {
        let _ = read
            .bytes(RomAddress::new(BANK, lower), DEFINITION_BYTES)
            .ok()?;
    }
    Some(pointers)
}

fn frame_pointers(read: Reader<'_>, first: u16, frame: usize) -> Result<FramePointers, Refused> {
    let address = read.advance(
        RomAddress::new(BANK, first),
        frame.wrapping_mul(FRAME_BYTES),
    )?;
    let [top_list, top_entry, bottom_list, bottom_entry] = read.array(address)?;
    let pointer = |lists, list, entry| -> Result<u16, Refused> {
        let pointer = read.word(read.advance(lists, usize::from(list).wrapping_mul(2))?)?;
        let offset = u16::from(entry).wrapping_mul(7);
        Ok(pointer.wrapping_add(offset))
    };
    let top = pointer(TOP_LISTS, top_list, top_entry)?;
    let bottom = if bottom_list == NO_BOTTOM {
        None
    } else {
        Some(pointer(BOTTOM_LISTS, bottom_list, bottom_entry)?)
    };
    Ok(FramePointers { top, bottom })
}

#[must_use]
const fn decode_definition(bytes: [u8; DEFINITION_BYTES]) -> TileDefinition {
    let [
        low,
        high,
        bank,
        first_low,
        first_high,
        second_low,
        second_high,
    ] = bytes;
    TileDefinition {
        source: GraphicsRef {
            bank,
            offset: u16::from_le_bytes([low, high]),
        },
        first: u16::from_le_bytes([first_low, first_high]),
        second: u16::from_le_bytes([second_low, second_high]),
    }
}

pub(in crate::samus) fn load(
    rom: Lorom<'_>,
    delays: &AnimationDelays,
    poses: &Poses,
) -> Result<SamusTiles, Refused> {
    let read = Reader::new(rom, "Samus tile definitions");
    let mut by_pose = Vec::with_capacity(usize::from(POSE_COUNT));
    for index in 0..POSE_COUNT {
        let first = read
            .word(read.advance(ANIMATION_DEFINITIONS, usize::from(index).wrapping_mul(2))?)
            .map_err(|error| error.in_record(&format!("pose {index}")))?;
        let pose = PoseId(index);
        let listed = delays.of(pose).map(DelayList::len).unwrap_or_default();
        let count = listed.max(
            reached(poses, pose)
                .map(|frame| usize::from(frame.0).wrapping_add(1))
                .unwrap_or_default(),
        );
        let frames: Vec<FramePointers> = (0..count)
            .map_while(|frame| readable_pointers(read, first, frame))
            .collect();
        by_pose.push(frames);
    }
    let mut pointers: Vec<u16> = by_pose
        .iter()
        .flatten()
        .flat_map(|frame| std::iter::once(frame.top).chain(frame.bottom))
        .collect();
    pointers.sort_unstable();
    pointers.dedup();
    let definitions = pointers
        .iter()
        .map(|&pointer| {
            let address = RomAddress::new(BANK, pointer);
            let bytes = read.array(address)?;
            Ok(decode_definition(bytes))
        })
        .collect::<Result<Vec<_>, Refused>>()?;
    let id = |pointer: u16| -> Result<TileDefinitionId, Refused> {
        let index = pointers
            .binary_search(&pointer)
            .map_err(|_| read.refused(Why::Layout))?;
        u16::try_from(index)
            .map(TileDefinitionId)
            .map_err(|_| read.refused(Why::Range))
    };
    let frames = by_pose
        .iter()
        .map(|frames| {
            frames
                .iter()
                .map(|frame| {
                    Ok(FrameTiles {
                        top: id(frame.top)?,
                        bottom: frame.bottom.map(id).transpose()?,
                    })
                })
                .collect::<Result<Vec<_>, Refused>>()
        })
        .collect::<Result<_, _>>()?;
    Ok(SamusTiles::with_pointers(frames, pointers, definitions))
}

pub fn graphics(rom: Lorom<'_>, banks: std::ops::RangeInclusive<u8>) -> Result<Graphics, Refused> {
    let read = Reader::new(rom, "Samus graphics");
    let selected_banks = banks
        .map(|bank| {
            let bytes = read.bytes(RomAddress::new(bank, ROM_HALF), BANK_BYTES)?;
            Ok((bank, bytes.to_vec()))
        })
        .collect::<Result<_, Refused>>()?;
    Ok(Graphics::new(selected_banks))
}

#[cfg(test)]
mod tests;
