use serde::{Deserialize, Serialize};

use types::item_controls::{ItemControlOutcome, ItemSwitchEligibility};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Remaining {
    Ready,
    One,
    Two,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CannonDelay(Remaining);

const INITIAL_FRAMES: u8 = 2;

impl CannonDelay {
    pub const INITIAL: Self = Self(Remaining::Two);

    #[must_use]
    pub const fn new(frames: u8) -> Option<Self> {
        match frames {
            0 => Some(Self(Remaining::Ready)),
            1 => Some(Self(Remaining::One)),
            INITIAL_FRAMES => Some(Self::INITIAL),
            _ => None,
        }
    }

    #[must_use]
    pub const fn remaining(self) -> u8 {
        match self.0 {
            Remaining::Ready => 0,
            Remaining::One => 1,
            Remaining::Two => INITIAL_FRAMES,
        }
    }

    #[must_use]
    pub const fn may_follow(self) -> bool {
        matches!(self.0, Remaining::Ready)
    }

    pub(crate) fn after(self, controls: ItemControlOutcome) -> Self {
        let answer = match controls {
            ItemControlOutcome::Skipped => return self,
            ItemControlOutcome::Ran(answer) => answer,
        };
        if answer.eligibility == ItemSwitchEligibility::CannotSwitch {
            return self;
        }
        if answer.before != answer.after {
            return Self(Remaining::One);
        }
        Self(match self.0 {
            Remaining::Ready | Remaining::One => Remaining::Ready,
            Remaining::Two => Remaining::One,
        })
    }
}
