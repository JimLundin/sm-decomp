use super::records::animation::{
    AnimationDelays, AnimationFrame, BOOST_STAGES, BySpeed, DelayItem, DelayList, FAST_FALL_FRAME,
    FAST_FALLS, Instruction, ItemBits, RISING_FRAME, RISINGS, RunPaces, wall_jump_frame,
};
use super::records::{MovementType, Poses};
use super::{POSE_COUNT, frame_end};
use crate::reader::{Reader, Refused, Why};
use crate::rom::{Lorom, RomAddress};
use data::pose::PoseId;

const WALL_JUMP_REACH: usize = 0x16;

#[must_use]
pub(super) fn reached(poses: &Poses, pose: PoseId) -> Option<AnimationFrame> {
    if matches!(poses.get(pose)?.movement, MovementType::SpinJumping) {
        Some(wall_jump_frame(pose))
    } else if FAST_FALLS.contains(&pose) {
        Some(FAST_FALL_FRAME)
    } else if RISINGS.contains(&pose) {
        Some(RISING_FRAME)
    } else {
        None
    }
}

const LIST_LIMIT: usize = 0x100;

#[cfg(test)]
#[must_use]
fn decode_delays(bytes: &[u8]) -> Option<DelayList> {
    decode_through(bytes, None)
}

struct DelayWalk {
    next: usize,
    reached: usize,
}

impl DelayWalk {
    fn through(reached: Option<AnimationFrame>) -> Self {
        Self {
            next: 0,
            reached: reached.map(frame_end).unwrap_or_default(),
        }
    }

    fn advance(&mut self, item: DelayItem) -> Option<usize> {
        if item == DelayItem::Instruction(Instruction::WallJump) {
            self.reached = self.reached.max(self.next.wrapping_add(WALL_JUMP_REACH));
        }
        self.next = self.next.wrapping_add(item.size());
        if self.next >= self.reached
            && !matches!(
                item,
                DelayItem::Delay(_)
                    | DelayItem::Instruction(
                        Instruction::NoOp(_)
                            | Instruction::LoopIfHealthy
                            | Instruction::DrainedFalling
                            | Instruction::WallJump
                    )
            )
        {
            Some(self.next)
        } else {
            None
        }
    }
}

fn walk_end(walk: &mut DelayWalk, bytes: &[u8]) -> Option<usize> {
    if walk.next >= LIST_LIMIT {
        None
    } else {
        match walk.advance(item(bytes.get(walk.next..)?)?) {
            Some(end) => Some(end),
            None => walk_end(walk, bytes),
        }
    }
}

#[must_use]
fn decode_through(bytes: &[u8], reached: Option<AnimationFrame>) -> Option<DelayList> {
    let mut walk = DelayWalk::through(reached);
    let end = walk_end(&mut walk, bytes)?;
    let items = (0..end)
        .map(|offset| bytes.get(offset..).and_then(item))
        .collect::<Option<_>>()?;
    Some(DelayList::new(bytes.get(..end)?.to_vec(), items))
}

fn pose(value: u8) -> PoseId {
    PoseId(u16::from(value))
}

fn by_speed(still: u8, moving: u8) -> BySpeed {
    BySpeed {
        still: pose(still),
        moving: pose(moving),
    }
}

fn item(bytes: &[u8]) -> Option<DelayItem> {
    let (&byte, operands) = bytes.split_first()?;
    if byte & 0x80 == 0 {
        Some(DelayItem::Delay(byte))
    } else {
        let instruction = match byte & 0x0F {
            6 => Instruction::LoopIfHealthy,
            7 => Instruction::DrainedFalling,
            8 => Instruction::AutoJumpTransition(pose(operands.first().copied()?)),
            9 => {
                let &[
                    low,
                    high,
                    still_without,
                    moving_without,
                    still_with,
                    moving_with,
                ] = operands.first_chunk()?;
                Instruction::ByItemsAndSpeed {
                    items: ItemBits(u16::from_le_bytes([low, high])),
                    without: by_speed(still_without, moving_without),
                    with: by_speed(still_with, moving_with),
                }
            }
            0x0A => {
                let &[still, moving] = operands.first_chunk()?;
                Instruction::BySpeed(by_speed(still, moving))
            }
            0x0B => Instruction::WallJump,
            0x0C => {
                let &[low, high, without, with] = operands.first_chunk()?;
                Instruction::ByItems {
                    items: ItemBits(u16::from_le_bytes([low, high])),
                    without: pose(without),
                    with: pose(with),
                }
            }
            0x0D => Instruction::Transition(pose(operands.first().copied()?)),
            0x0E => Instruction::GoBack(operands.first().copied()?),
            0x0F => Instruction::Loop,
            _ => Instruction::NoOp(byte),
        };
        Some(DelayItem::Instruction(instruction))
    }
}

const ANIMATION_DELAYS: RomAddress = RomAddress::new(0x91, 0xB010);

const RUNNING_DELAYS: RomAddress = RomAddress::new(0x91, 0xB5D1);

const LIST_BANK: u8 = 0x91;
const CONTACT_COUNT: u16 = 10;

fn list_at(
    reader: Reader<'_>,
    pointer: RomAddress,
    reached: Option<AnimationFrame>,
) -> Result<DelayList, Refused> {
    let target = RomAddress::new(LIST_BANK, reader.word(pointer)?);
    decode_through(reader.tail(target)?, reached).ok_or_else(|| reader.refused(Why::Layout))
}

fn pose_delays(read: Reader<'_>, poses: &Poses, index: u16) -> Result<DelayList, Refused> {
    let name = format!("Samus pose {index} animation delays");
    let record_reader = read.record(&name);
    let pointer = record_reader.advance(ANIMATION_DELAYS, usize::from(index).wrapping_mul(2))?;
    let pose = PoseId(index);
    list_at(record_reader, pointer, reached(poses, pose))
}

pub fn delays(rom: Lorom<'_>, poses: &Poses) -> Result<AnimationDelays, Refused> {
    let read = Reader::new(rom, "Samus animation delays");
    let decoded_poses = (0..POSE_COUNT)
        .map(|index| pose_delays(read, poses, index))
        .collect::<Result<Vec<DelayList>, Refused>>()?;
    let running = list_at(
        read.record("Samus running animation delays"),
        RUNNING_DELAYS,
        None,
    )?;
    let contact_start = RomAddress::new(0x90, 0xA424);
    let contact_bytes = read
        .record("Samus running contacts")
        .bytes(contact_start, usize::from(CONTACT_COUNT))?;
    let contacts = contact_bytes
        .iter()
        .zip(0..CONTACT_COUNT)
        .filter(|&(&mark, _)| mark != 0)
        .map(|(_, index)| AnimationFrame(index))
        .collect();
    Ok(AnimationDelays::new(decoded_poses, running, contacts))
}

const BOOSTED_RUNNING_DELAYS: RomAddress = RomAddress::new(0x91, 0xB5DE);

const PACE_LIMIT: usize = 0x20;

fn pace(reader: Reader<'_>, pointer: RomAddress) -> Result<Vec<u8>, Refused> {
    let list = reader.tail(RomAddress::new(LIST_BANK, reader.word(pointer)?))?;
    Ok(list
        .iter()
        .take(PACE_LIMIT)
        .take_while(|&&byte| (byte & 0x80) == 0)
        .copied()
        .collect())
}

fn boosted_pace(read: Reader<'_>, index: usize) -> Result<Vec<u8>, Refused> {
    let name = format!("Samus boosted running pace {index}");
    let record_reader = read.record(&name);
    let pointer = record_reader.advance(BOOSTED_RUNNING_DELAYS, index.wrapping_mul(2))?;
    pace(record_reader, pointer)
}

pub fn paces(rom: Lorom<'_>) -> Result<RunPaces, Refused> {
    let read = Reader::new(rom, "Samus running pace");
    let boosted = (0..BOOST_STAGES)
        .map(|index| boosted_pace(read, index))
        .collect::<Result<Vec<Vec<u8>>, Refused>>()?
        .try_into()
        .map_err(|_| read.refused(Why::Layout))?;
    Ok(RunPaces {
        plain: pace(read, RUNNING_DELAYS)?,
        boosted,
    })
}

#[cfg(test)]
mod tests;
