use crate::reader::{Reader, Refused, Why};
use crate::rom::{Lorom, RomAddress};
pub mod records;
use self::records::animation::AnimationFrame;
use self::records::{MovementType, PoseDefinition, PoseFacing, Poses, Shot};
use data::pose::PoseId;

pub mod animation;
pub mod spritemaps;
pub mod tiles;

pub(crate) const POSE_DEFINITIONS: RomAddress = RomAddress::new(0x91, 0xB629);

pub(crate) const POSE_COUNT: u16 = 0xFD;

pub(crate) const DEFINITION_BYTES: usize = 8;

fn frame_end(AnimationFrame(frame): AnimationFrame) -> usize {
    usize::from(frame).strict_add(1)
}

pub fn poses(rom: Lorom<'_>) -> Result<Poses, Refused> {
    let read = Reader::new(rom, "Samus pose definitions");
    let entries = read.records::<DEFINITION_BYTES>(POSE_DEFINITIONS, usize::from(POSE_COUNT))?;
    decode_poses(entries)
}

fn decode_poses(entries: &[[u8; DEFINITION_BYTES]]) -> Result<Poses, Refused> {
    let definitions = entries
        .iter()
        .zip(0..POSE_COUNT)
        .map(|(&entry, number)| definition(PoseId(number), entry))
        .collect::<Result<Vec<PoseDefinition>, Refused>>()?;
    Ok(Poses::new(definitions))
}

fn definition(
    pose: PoseId,
    [facing, movement, next, shot, y_offset, _, y_radius, _]: [u8; DEFINITION_BYTES],
) -> Result<PoseDefinition, Refused> {
    Ok(PoseDefinition {
        facing: PoseFacing::from(facing),
        movement: MovementType::from_number(movement)
            .map_err(|_| super::pose_fault(pose, "movement type", Why::Unknown))?,
        next: match next {
            0xFF => None,
            target => Some(PoseId(u16::from(target))),
        },
        shot: Shot::from_number(shot)
            .map_err(|_| super::pose_fault(pose, "shot direction", Why::Unknown))?,
        y_offset: i8::from_le_bytes([y_offset]),
        y_radius,
    })
}

#[cfg(test)]
mod tests;
