//! Decode Samus's tables into the records consumed by the engine and content importer.

use crate::reader::{Reader, Refused, Why};
use crate::rom::{Lorom, RomAddress};
pub mod records;
use self::records::{MovementType, PoseDefinition, PoseFacing, Poses, Shot};
use data::pose::PoseId;

pub mod animation;
pub mod spritemaps;
pub mod tiles;

/// Where the pose definitions table starts in the ROM, for decoders that read it directly.
pub(crate) const POSE_DEFINITIONS: RomAddress = RomAddress::new(0x91, 0xB629);

/// The poses the table defines: 0 to 0xFC, ending where the next table begins.
pub(crate) const POSE_COUNT: usize = 0xFD;

/// Bytes a definition.
const DEFINITION_BYTES: usize = 8;

/// The table in `rom`.
///
/// # Errors
///
/// [`Refused`] when the table is outside the image or holds a byte no pose can.
pub fn poses(rom: Lorom<'_>) -> Result<Poses, Refused> {
    let read = Reader::new(rom, "Samus pose definitions");
    let bytes = read.bytes(POSE_DEFINITIONS, POSE_COUNT.wrapping_mul(DEFINITION_BYTES))?;
    decode_poses(bytes)
}

/// The table from its bytes, eight a pose; a trailing partial entry is ignored.
///
/// # Errors
///
/// [`Refused`] when an entry holds a movement type or shot byte no pose can.
fn decode_poses(bytes: &[u8]) -> Result<Poses, Refused> {
    let (entries, _) = bytes.as_chunks::<DEFINITION_BYTES>();
    let definitions = entries
        .iter()
        .zip(0_u16..)
        .map(|(entry, number)| definition(PoseId(number), *entry))
        .collect::<Result<_, _>>()?;
    Ok(Poses::new(definitions))
}

/// One entry; its two unused bytes are not kept.
fn definition(
    pose: PoseId,
    [facing, movement, next, shot, y_offset, _, y_radius, _]: [u8; DEFINITION_BYTES],
) -> Result<PoseDefinition, Refused> {
    Ok(PoseDefinition {
        facing: PoseFacing::from(facing),
        movement: MovementType::try_from(movement)
            .map_err(|_| super::pose_fault(pose, "movement type", Why::Unknown))?,
        next: (next != 0xFF).then_some(PoseId(u16::from(next))),
        shot: Shot::try_from(shot)
            .map_err(|_| super::pose_fault(pose, "shot direction", Why::Unknown))?,
        y_offset: i8::from_le_bytes([y_offset]),
        y_radius,
    })
}

#[cfg(test)]
mod tests;

// ROM sources for the data above, kept out of the public docs (the original's bank and
// RAM addresses, as the decoders use them):
// Samus's poses: the bank $91 pose definitions table, decoded into typed records.
// Bank $91 log, `$91:B629` "Pose definitions": eight bytes a pose, for poses 0 to $FC:
// (<https://patrickjohnston.org/bank/91#fB629>).
// How a pose moves Samus: the movement type the bank $90 movement handler dispatches on.
// The names follow the bank $90 log's movement type list.
// The table's first entry (bank $91 log).
// The poses the table defines: 0 to $FC, ending where the next table begins (`$91:BE11`).
