//! Decode Samus's tile upload tables and the graphics they reference.

use super::POSE_COUNT;
use super::animation::reached;
use super::records::Poses;
use super::records::animation::{AnimationDelays, DelayList};
use super::records::tiles::{FrameTiles, SamusTiles, TileDefinition, TileDefinitionId};
use crate::reader::{Reader, Refused};
use crate::rom::{Lorom, RomAddress};
use data::dma::{Graphics, GraphicsRef};
use data::pose::PoseId;

/// Bytes in a `LoROM` bank's ROM half.
const BANK_BYTES: usize = 0x8000;
/// Where a bank's ROM half starts.
const ROM_HALF: u16 = 0x8000;

/// Bank `$92`, which holds the tables and the definitions.
const BANK: u8 = 0x92;
/// Each pose's first animation definition.
const ANIMATION_DEFINITIONS: RomAddress = RomAddress::new(BANK, 0xD94E);
/// The top half's tiles definition lists.
const TOP_LISTS: RomAddress = RomAddress::new(BANK, 0xD91E);
/// The bottom half's tiles definition lists.
const BOTTOM_LISTS: RomAddress = RomAddress::new(BANK, 0xD938);
/// An animation definition's bytes: the top half's list and entry, then the bottom half's.
const FRAME_BYTES: usize = 4;
/// A tiles definition's bytes: the long source, then the two parts' sizes.
const DEFINITION_BYTES: usize = 7;
/// The bottom half's list byte for a frame without bottom tiles; vanilla has none.
const NO_BOTTOM: u8 = 0xFF;
/// The banks Samus's graphics are in.
pub const GRAPHICS_BANKS: std::ops::RangeInclusive<u8> = 0x9B..=0x9F;

/// A frame's top and bottom tiles definition pointers, as `$92:8000` computes them.
fn frame_pointers(
    read: Reader<'_>,
    first: u16,
    frame: usize,
) -> Result<(u16, Option<u16>), Refused> {
    let address = read.advance(
        RomAddress::new(BANK, first),
        frame.wrapping_mul(FRAME_BYTES),
    )?;
    let [top_list, top_entry, bottom_list, bottom_entry] = read.array(address)?;
    let pointer = |lists, list, entry| -> Result<u16, Refused> {
        let list = read.word(read.advance(lists, usize::from(list).wrapping_mul(2))?)?;
        let offset = u16::from(entry).wrapping_mul(7);
        Ok(list.wrapping_add(offset))
    };
    let top = pointer(TOP_LISTS, top_list, top_entry)?;
    let bottom = if bottom_list == NO_BOTTOM {
        None
    } else {
        Some(pointer(BOTTOM_LISTS, bottom_list, bottom_entry)?)
    };
    Ok((top, bottom))
}

/// The definition from its seven bytes.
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

/// The tables from the ROM, for as many frames of each pose as its delay list has, and
/// for a spin jump through the frame its wall jump check reaches past the list.
///
/// A pose's frames end early at the first whose definition isn't in the image: past
/// the frames her animation reaches, the lists run into other data.
///
/// # Errors
///
/// [`Refused`] if the pose table isn't in the image.
pub(in crate::samus) fn load(
    rom: Lorom<'_>,
    delays: &AnimationDelays,
    poses: &Poses,
) -> Result<SamusTiles, Refused> {
    let read = Reader::new(rom, "Samus tile definitions");
    let mut by_pose = Vec::with_capacity(POSE_COUNT);
    for index in 0..POSE_COUNT {
        let first = read
            .word(read.advance(ANIMATION_DEFINITIONS, index.wrapping_mul(2))?)
            .map_err(|error| error.in_record(&format!("pose {index}")))?;
        let pose = PoseId(u16::try_from(index).unwrap_or(u16::MAX));
        let listed = delays.of(pose).map_or(0, DelayList::len);
        let count = listed
            .max(reached(poses, pose).map_or(0, |frame| usize::from(frame.0).wrapping_add(1)));
        let frames: Vec<(u16, Option<u16>)> = (0..count)
            .map_while(|frame| {
                let pointers = frame_pointers(read, first, frame).ok()?;
                let (top, bottom) = pointers;
                let readable = |pointer: u16| {
                    read.bytes(RomAddress::new(BANK, pointer), DEFINITION_BYTES)
                        .is_ok()
                };
                (readable(top) && bottom.is_none_or(readable)).then_some(pointers)
            })
            .collect();
        by_pose.push(frames);
    }
    let mut pointers: Vec<u16> = by_pose
        .iter()
        .flatten()
        .flat_map(|&(top, bottom)| std::iter::once(top).chain(bottom))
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
    let id = |pointer: u16| {
        let index = pointers.binary_search(&pointer).unwrap_or_default();
        TileDefinitionId(u16::try_from(index).unwrap_or(u16::MAX))
    };
    let frames = by_pose
        .iter()
        .map(|frames| {
            frames
                .iter()
                .map(|&(top, bottom)| FrameTiles {
                    top: id(top),
                    bottom: bottom.map(id),
                })
                .collect()
        })
        .collect();
    Ok(SamusTiles::with_pointers(frames, pointers, definitions))
}

/// The banks `banks` from the ROM.
///
/// # Errors
///
/// [`Refused`] if a bank isn't in the image.
pub fn graphics(rom: Lorom<'_>, banks: std::ops::RangeInclusive<u8>) -> Result<Graphics, Refused> {
    let read = Reader::new(rom, "Samus graphics");
    let banks = banks
        .map(|bank| {
            let bytes = read.bytes(RomAddress::new(bank, ROM_HALF), BANK_BYTES)?;
            Ok((bank, bytes.to_vec()))
        })
        .collect::<Result<_, Refused>>()?;
    Ok(Graphics::new(banks))
}

#[cfg(test)]
mod tests;

// ROM sources for the data above, kept out of the public docs (the original's bank and
// RAM addresses, as the decoders use them):
// Bank `$92` log (<https://patrickjohnston.org/bank/92>), set Samus tiles definitions for
// current animation `$92:8000`: the pose's first animation definition is
// `[$92:D94E + pose * 2]`, four bytes a frame. Bytes 0 and 1 pick the top half's tiles
// definition, `[$92:D91E + byte 0 * 2] + byte 1 * 7`; bytes 2 and 3 the bottom half's from
// `$92:D938`, none when byte 2 is `FFh`. Bank `$80` log, transfer Samus tiles to VRAM
// `$80:9376`: a tiles definition is a long source address, part 1's size and part 2's
// The definition the original keeps at `pointer` in bank `$92`.
// The bank `$92` pointer the original keeps for `id`.
// Graphics from parts, for tests: each bank's ROM half, from `$8000`.
