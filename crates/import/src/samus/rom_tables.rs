use crate::reader::{Reader, Refused, Why};
use crate::rom::{Lorom, RomAddress};
pub mod records;
use self::records::{MovementType, PoseDefinition, PoseFacing, Poses, Shot};
use data::pose::PoseId;

pub mod animation;
pub mod spritemaps;
pub mod tiles;

pub(crate) const POSE_DEFINITIONS: RomAddress = RomAddress::new(0x91, 0xB629);

pub(crate) const POSE_COUNT: usize = 0xFD;

const DEFINITION_BYTES: usize = 8;

pub fn poses(rom: Lorom<'_>) -> Result<Poses, Refused> {
    let read = Reader::new(rom, "Samus pose definitions");
    let bytes = read.bytes(POSE_DEFINITIONS, POSE_COUNT.wrapping_mul(DEFINITION_BYTES))?;
    decode_poses(bytes)
}

fn decode_poses(bytes: &[u8]) -> Result<Poses, Refused> {
    let (entries, _) = bytes.as_chunks::<DEFINITION_BYTES>();
    let definitions = entries
        .iter()
        .zip(0_u16..)
        .map(|(entry, number)| definition(PoseId(number), *entry))
        .collect::<Result<_, _>>()?;
    Ok(Poses::new(definitions))
}

fn definition(
    pose: PoseId,
    [facing, movement, next, shot, y_offset, _, y_radius, _]: [u8; DEFINITION_BYTES],
) -> Result<PoseDefinition, Refused> {
    Ok(PoseDefinition {
        facing: PoseFacing::from(facing),
        movement: MovementType::try_from(movement)
            .map_err(|_| super::pose_fault(pose, "movement type", Why::Unknown))?,
        next: match next {
            0xFF => None,
            target => Some(PoseId(u16::from(target))),
        },
        shot: Shot::try_from(shot)
            .map_err(|_| super::pose_fault(pose, "shot direction", Why::Unknown))?,
        y_offset: i8::from_le_bytes([y_offset]),
        y_radius,
    })
}

#[cfg(test)]
mod tests;
