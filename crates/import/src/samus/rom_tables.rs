//! Decode Samus's tables into the records consumed by the engine and content importer.

use crate::rom::{AddressError, Lorom, RomAddress};
use data::pose::{MovementType, PoseDefinition, PoseFacing, PoseId, Poses, Shot};

pub mod animation;
pub mod spritemaps;
pub mod tiles;

/// Where the pose definitions table starts in the ROM, for decoders that read it directly.
pub(crate) const POSE_DEFINITIONS: RomAddress = RomAddress::new(0x91, 0xB629);

/// The poses the table defines: 0 to 0xFC, ending where the next table begins.
pub(crate) const POSE_COUNT: usize = 0xFD;

/// Bytes a definition.
const DEFINITION_BYTES: usize = 8;

/// Why the pose table doesn't decode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PoseError {
    /// The table isn't in the image.
    Address(AddressError),
    /// A pose's movement type is past the movement handler's table.
    MovementType {
        /// The pose.
        pose: PoseId,
        /// The byte.
        value: u8,
    },
    /// A pose's shot byte has a clear high nybble but no direction.
    Shot {
        /// The pose.
        pose: PoseId,
        /// The byte.
        value: u8,
    },
}

/// The table in `rom`.
///
/// # Errors
///
/// [`PoseError`] when the table is outside the image or holds a byte no pose can.
pub fn poses(rom: Lorom<'_>) -> Result<Poses, PoseError> {
    let bytes = rom
        .read(POSE_DEFINITIONS, POSE_COUNT.wrapping_mul(DEFINITION_BYTES))
        .map_err(PoseError::Address)?;
    decode_poses(bytes)
}

/// The table from its bytes, eight a pose; a trailing partial entry is ignored.
///
/// # Errors
///
/// [`PoseError`] when an entry holds a movement type or shot byte no pose can.
fn decode_poses(bytes: &[u8]) -> Result<Poses, PoseError> {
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
) -> Result<PoseDefinition, PoseError> {
    Ok(PoseDefinition {
        facing: PoseFacing::from(facing),
        movement: MovementType::try_from(movement)
            .map_err(|value| PoseError::MovementType { pose, value })?,
        next: (next != 0xFF).then_some(PoseId(u16::from(next))),
        shot: Shot::try_from(shot).map_err(|value| PoseError::Shot { pose, value })?,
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
