use super::PoseId;
use serde::{Deserialize, Serialize};

#[derive(
    Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash,
)]
pub struct AnimationFrame(pub u16);

impl AnimationFrame {
    #[must_use]
    pub const fn index(self) -> usize {
        types::bounded::word_index(self.0)
    }

    #[must_use]
    pub const fn signed(self) -> i16 {
        i16::from_le_bytes(self.0.to_le_bytes())
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ItemBits(pub u16);

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct BySpeed {
    pub still: PoseId,
    pub moving: PoseId,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Instruction {
    NoOp(u8),
    LoopIfHealthy,
    DrainedFalling,
    AutoJumpTransition(PoseId),
    ByItemsAndSpeed {
        items: ItemBits,
        without: BySpeed,
        with: BySpeed,
    },
    BySpeed(BySpeed),
    WallJump,
    ByItems {
        items: ItemBits,
        without: PoseId,
        with: PoseId,
    },
    Transition(PoseId),
    GoBack(u8),
    Loop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DelayStep {
    pub frame: AnimationFrame,
    pub item: DelayItem,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DelayItem {
    Delay(u8),
    Instruction(Instruction),
}

impl DelayItem {
    #[must_use]
    pub const fn size(self) -> usize {
        match self {
            Self::Delay(_)
            | Self::Instruction(
                Instruction::NoOp(_)
                | Instruction::LoopIfHealthy
                | Instruction::DrainedFalling
                | Instruction::WallJump
                | Instruction::Loop,
            ) => 1,
            Self::Instruction(
                Instruction::AutoJumpTransition(_)
                | Instruction::Transition(_)
                | Instruction::GoBack(_),
            ) => 2,
            Self::Instruction(Instruction::BySpeed(_)) => 3,
            Self::Instruction(Instruction::ByItems { .. }) => 5,
            Self::Instruction(Instruction::ByItemsAndSpeed { .. }) => 7,
        }
    }
}

impl Default for DelayItem {
    fn default() -> Self {
        Self::Delay(0)
    }
}

pub const WALL_JUMP_FRAME: AnimationFrame = AnimationFrame(0x0B);
pub const SCREW_ATTACK_WALL_JUMP_FRAME: AnimationFrame = AnimationFrame(0x1B);
const SCREW_ATTACK: [PoseId; 2] = [PoseId(0x81), PoseId(0x82)];

#[must_use]
pub fn wall_jump_frame(pose: PoseId) -> AnimationFrame {
    if SCREW_ATTACK.contains(&pose) {
        SCREW_ATTACK_WALL_JUMP_FRAME
    } else {
        WALL_JUMP_FRAME
    }
}

pub const FAST_FALLS: [PoseId; 4] = [PoseId(0x29), PoseId(0x2A), PoseId(0x67), PoseId(0x68)];
pub const FAST_FALL_FRAME: AnimationFrame = AnimationFrame(5);
pub const RISINGS: [PoseId; 2] = [PoseId(0x4D), PoseId(0x4E)];
pub const RISING_FRAME: AnimationFrame = AnimationFrame(1);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DelayList {
    bytes: Vec<u8>,
    items: Vec<DelayItem>,
}

impl DelayList {
    #[must_use]
    pub const fn len(&self) -> usize {
        self.bytes.len()
    }

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    #[must_use]
    pub fn at(&self, frame: AnimationFrame) -> Option<DelayItem> {
        self.items.get(frame.index()).copied()
    }

    #[must_use]
    pub fn byte(&self, frame: AnimationFrame) -> Option<u8> {
        self.bytes.get(frame.index()).copied()
    }

    #[must_use]
    pub fn steps(&self) -> Vec<DelayStep> {
        core::iter::successors(self.step_at(0), |step| {
            self.step_at(step.frame.index().wrapping_add(step.item.size()))
        })
        .collect()
    }

    fn step_at(&self, at: usize) -> Option<DelayStep> {
        let frame = AnimationFrame(u16::try_from(at).ok()?);
        let item = self.at(frame)?;
        Some(DelayStep { frame, item })
    }

    #[must_use]
    pub const fn new(bytes: Vec<u8>, items: Vec<DelayItem>) -> Self {
        Self { bytes, items }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AnimationDelays {
    poses: Vec<DelayList>,
    running: DelayList,
    contacts: Vec<AnimationFrame>,
}

impl AnimationDelays {
    #[must_use]
    pub const fn new(
        poses: Vec<DelayList>,
        running: DelayList,
        contacts: Vec<AnimationFrame>,
    ) -> Self {
        Self {
            poses,
            running,
            contacts,
        }
    }

    #[must_use]
    pub fn contacts(&self) -> &[AnimationFrame] {
        &self.contacts
    }

    #[must_use]
    pub fn of(&self, pose: PoseId) -> Option<&DelayList> {
        self.poses.get(pose.index())
    }

    #[must_use]
    pub const fn running(&self) -> &DelayList {
        &self.running
    }
}

pub const BOOST_STAGES: usize = 5;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RunPaces {
    pub plain: Vec<u8>,
    pub boosted: [Vec<u8>; BOOST_STAGES],
}
