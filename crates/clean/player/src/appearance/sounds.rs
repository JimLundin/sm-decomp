use crate::appearance::clip::{BoostStage, Clip, Frames};
use crate::pose::Action;
use types::{Item, QueueAllowance, Set};

use crate::appearance::inputs::{Activity, Charge, Figure, Inputs};
use crate::appearance::state::{Animation, Playhead};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Sound {
    Footstep,
    Boosting,
    PlainSpin,
    SpaceJump,
    ScrewAttack,
    SpinEnded,
    SamusSilence,
    Hurt,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoundQueue {
    Footsteps,
    Samus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SoundOffer {
    pub sound: Sound,
    pub queue: SoundQueue,
    pub allowance: QueueAllowance,
}

impl Sound {
    #[must_use]
    pub const fn offer(self) -> SoundOffer {
        SoundOffer {
            sound: self,
            queue: self.queue(),
            allowance: self.allowance(),
        }
    }

    const fn queue(self) -> SoundQueue {
        match self {
            Self::Footstep | Self::Boosting => SoundQueue::Footsteps,
            Self::PlainSpin
            | Self::SpaceJump
            | Self::ScrewAttack
            | Self::SpinEnded
            | Self::SamusSilence
            | Self::Hurt => SoundQueue::Samus,
        }
    }

    const fn allowance(self) -> QueueAllowance {
        match self {
            Self::Footstep
            | Self::Boosting
            | Self::PlainSpin
            | Self::SpaceJump
            | Self::ScrewAttack
            | Self::Hurt => QueueAllowance(6),
            Self::SpinEnded | Self::SamusSilence => QueueAllowance(15),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spin {
    Plain,
    SpaceJump,
    ScrewAttack,
}

impl Spin {
    #[must_use]
    pub fn of(items: &Set<Item>) -> Self {
        if items[Item::ScrewAttack] {
            Self::ScrewAttack
        } else if items[Item::SpaceJump] {
            Self::SpaceJump
        } else {
            Self::Plain
        }
    }

    #[must_use]
    pub const fn sound(self) -> Sound {
        match self {
            Self::Plain => Sound::PlainSpin,
            Self::SpaceJump => Sound::SpaceJump,
            Self::ScrewAttack => Sound::ScrewAttack,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GraphicalContact {
    pub figure: Figure,
    pub playhead: Playhead,
}

#[must_use]
pub fn foot_contact(
    at_start: Animation,
    inputs: &Inputs,
    clip: &Clip,
) -> (Option<GraphicalContact>, Option<Sound>) {
    let (figure, playhead) = (inputs.figure, at_start.playhead);
    let contact = if figure.pose.action == Action::Running
        && playhead.time_left == Frames::LAST
        && clip.contacts.contains(&playhead.step)
        && clip.hold(playhead.step).is_some()
    {
        Some(GraphicalContact { figure, playhead })
    } else {
        None
    };
    let quiet =
        at_start.stage == BoostStage::Boosting || inputs.activities.values().any(|&active| active);
    let sound = if contact.is_some() && !quiet {
        Some(Sound::Footstep)
    } else {
        None
    };
    (contact, sound)
}

#[must_use]
pub fn spin_start(inputs: &Inputs) -> Option<Sound> {
    let (from, takes) = (inputs.figure, inputs.figure_after);
    if from == takes
        || takes.pose.action != Action::Spinning
        || inputs.liquid.submerged == crate::appearance::Submersion::Submerged
    {
        return None;
    }
    let already_spinning = from.pose.action.spins();
    let spin = Spin::of(&inputs.items);
    let quiet = match spin {
        Spin::SpaceJump => false,
        Spin::ScrewAttack => already_spinning,
        Spin::Plain => already_spinning || inputs.activities[Activity::Cinematic],
    };
    if quiet { None } else { Some(spin.sound()) }
}

#[must_use]
pub const fn at_the_door(inputs: &Inputs) -> Option<Sound> {
    if inputs.figure_after.pose.action.spins() {
        return Some(Sound::SpinEnded);
    }
    if matches!(inputs.shoot_held, crate::appearance::ButtonHold::Released)
        && inputs.charge.frames() < Charge::QUIET_BELOW
    {
        Some(Sound::SamusSilence)
    } else {
        None
    }
}

#[must_use]
pub const fn spin_end(kept: Action, inputs: &Inputs) -> Option<Sound> {
    if kept.spins() && !inputs.figure_after.pose.action.spins() {
        Some(Sound::SpinEnded)
    } else {
        None
    }
}
