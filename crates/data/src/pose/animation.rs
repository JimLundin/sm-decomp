//! Samus's animation frames, delays and instructions.
//!
//! Animation frames identify byte offsets, including the offsets of instruction operands.
//! A list keeps the raw byte and decoded item at each offset for record observations.

use super::PoseId;
use serde::{Deserialize, Serialize};

/// An animation frame: the byte offset into the pose's delay list the original keeps.
#[derive(
    Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash,
)]
pub struct AnimationFrame(pub u16);

/// Equipment bits as the original's equipped items word holds them, an operand of the
/// item-dependent instructions.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ItemBits(pub u16);

/// The poses a transition picks between by Samus's Y speed.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct BySpeed {
    /// When her Y speed is zero.
    pub still: PoseId,
    /// Otherwise.
    pub moving: PoseId,
}

/// A delay list instruction, by the low nybble of its byte.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Instruction {
    /// Nybbles 0 to 5: nothing, the frame stays; the byte is kept.
    NoOp(u8),
    /// 6: back to the start if Samus's health is at least 30, else on.
    LoopIfHealthy,
    /// 7: the drained Samus falling movement handler, then on.
    DrainedFalling,
    /// 8: outside the demos, unless the prospective pose is a jump, enable the
    /// auto-jump hack and transition to the pose.
    AutoJumpTransition(PoseId),
    /// 9: transition by whether any of the items is equipped, then by Y speed.
    ByItemsAndSpeed {
        /// The items.
        items: ItemBits,
        /// Without them.
        without: BySpeed,
        /// With one of them.
        with: BySpeed,
    },
    /// 0xA (unused): transition by Y speed.
    BySpeed(BySpeed),
    /// 0xB: the wall jump's delay sequence for her items and the liquid.
    WallJump,
    /// 0xC (unused): transition by whether any of the items is equipped.
    ByItems {
        /// The items.
        items: ItemBits,
        /// The pose without them.
        without: PoseId,
        /// The pose with one of them.
        with: PoseId,
    },
    /// 0xD: transition to the pose, the animation finished.
    Transition(PoseId),
    /// 0xE: back this many bytes.
    GoBack(u8),
    /// 0xF: back to the start.
    Loop,
}

/// What a delay list holds at a frame.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DelayItem {
    /// Show the frame this many frames.
    Delay(u8),
    /// Run an instruction.
    Instruction(Instruction),
}

impl DelayItem {
    /// The bytes it takes: the instruction and its operands.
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

/// The frame from which a spin jump can wall jump.
///
/// The wall jump check compares the frame with it and, while the spin hasn't reached it,
/// sets the frame one before it, so the next tick reaches it whatever the delay list says.
pub const WALL_JUMP_FRAME: AnimationFrame = AnimationFrame(0x0B);
/// The screw attack's wall jump frame.
pub const SCREW_ATTACK_WALL_JUMP_FRAME: AnimationFrame = AnimationFrame(0x1B);
/// The screw attack poses, facing right and left.
const SCREW_ATTACK: [PoseId; 2] = [PoseId(0x81), PoseId(0x82)];

/// The frame from which a spin jump in `pose` can wall jump: the screw attack's or the
/// other spins'.
#[must_use]
pub fn wall_jump_frame(pose: PoseId) -> AnimationFrame {
    if SCREW_ATTACK.contains(&pose) {
        SCREW_ATTACK_WALL_JUMP_FRAME
    } else {
        WALL_JUMP_FRAME
    }
}

/// The falls whose animation a fast fall steps to [`FAST_FALL_FRAME`].
pub const FAST_FALLS: [PoseId; 4] = [PoseId(0x29), PoseId(0x2A), PoseId(0x67), PoseId(0x68)];
/// The frame a fast fall steps a fall's animation to.
pub const FAST_FALL_FRAME: AnimationFrame = AnimationFrame(5);
/// The straight jumps whose animation holds [`RISING_FRAME`] while she rises.
pub const RISINGS: [PoseId; 2] = [PoseId(0x4D), PoseId(0x4E)];
/// The frame a straight jump's animation holds while she rises.
pub const RISING_FRAME: AnimationFrame = AnimationFrame(1);

/// One delay list: the item at each frame, and the byte it is, which the original adds to
/// the frame timer whatever the item.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DelayList {
    bytes: Vec<u8>,
    items: Vec<DelayItem>,
}

impl DelayList {
    /// How many bytes the list has: the frames her animation can reach and the instruction
    /// bytes after them.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.bytes.len()
    }

    /// Whether the list has no bytes.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    /// The item at `frame`; `None` past the list's end.
    #[must_use]
    pub fn at(&self, frame: AnimationFrame) -> Option<DelayItem> {
        self.items.get(usize::from(frame.0)).copied()
    }

    /// The byte at `frame`; `None` past the list's end.
    #[must_use]
    pub fn byte(&self, frame: AnimationFrame) -> Option<u8> {
        self.bytes.get(usize::from(frame.0)).copied()
    }

    /// The items the list steps through from its start, each with its frame: an operand byte is
    /// no item's.
    pub fn steps(&self) -> impl Iterator<Item = (AnimationFrame, DelayItem)> + '_ {
        let mut at = 0_usize;
        core::iter::from_fn(move || {
            let frame = AnimationFrame(u16::try_from(at).ok()?);
            let item = self.at(frame)?;
            at = at.wrapping_add(item.size());
            Some((frame, item))
        })
    }

    /// A delay list with its decoded item at each byte offset.
    #[must_use]
    pub const fn new(bytes: Vec<u8>, items: Vec<DelayItem>) -> Self {
        Self { bytes, items }
    }
}

/// Every pose's delay list, and the running list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AnimationDelays {
    poses: Vec<DelayList>,
    running: DelayList,
    contacts: Vec<AnimationFrame>,
}

impl AnimationDelays {
    /// The table from each pose's list, the running list and its ground contact marks.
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

    /// Imported running pictures that make ground contact.
    #[must_use]
    pub fn contacts(&self) -> &[AnimationFrame] {
        &self.contacts
    }

    /// The list of `pose`; `None` past the table.
    #[must_use]
    pub fn of(&self, pose: PoseId) -> Option<&DelayList> {
        self.poses.get(usize::from(pose.0))
    }

    /// The running list for when Samus has running momentum without the speed booster.
    #[must_use]
    pub const fn running(&self) -> &DelayList {
        &self.running
    }
}

/// The speed booster's stages, each with its own running list.
pub const BOOST_STAGES: usize = 5;

/// The paces her run is played at: the delays of the running lists up to their first
/// instruction, one per frame of her running animations, without the speed booster and with
/// it at each of its stages.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RunPaces {
    /// The pace without the speed booster.
    pub plain: Vec<u8>,
    /// The pace with it, by stage, from the first.
    pub boosted: [Vec<u8>; BOOST_STAGES],
}
