use core::num;

use serde::{Deserialize, Serialize};
use types::bounded::Bounded;
use types::bounded_quantity;

const LONGEST_WAIT: u16 = 65_535;

bounded_quantity! {
    pub struct Wait(Bounded<num::NonZeroU16, 1, LONGEST_WAIT>) as u16;
}

impl Wait {
    pub const ONE: Self = Self(Bounded::LOWEST);

    #[must_use]
    pub const fn frames(self) -> u16 {
        self.get()
    }

    const fn counted_down(self) -> Option<Self> {
        Self::admitted(self.0.predecessor())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Quarter {
    First,
    Second,
    Third,
    Fourth,
}

impl Quarter {
    #[must_use]
    pub const fn next(self) -> Option<Self> {
        match self {
            Self::First => Some(Self::Second),
            Self::Second => Some(Self::Third),
            Self::Third => Some(Self::Fourth),
            Self::Fourth => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    Closed { wait: Wait },
    Closing { quarter: Quarter, wait: Wait },
    Lingering { wait: Wait },
    Locked { wait: Wait },
    Open { wait: Wait },
    Opening { quarter: Quarter, wait: Wait },
    Placed { wait: Wait },
    Slammed { wait: Wait },
    Slamming { quarter: Quarter, wait: Wait },
    Standing { wait: Wait },
    Starting { wait: Wait },
    Unseen { wait: Wait },
    Wall { wait: Wait },
}

impl Phase {
    #[must_use]
    pub fn counted_down(mut self) -> Option<Self> {
        let wait = self.wait_mut();
        *wait = wait.counted_down()?;
        Some(self)
    }

    const fn wait_mut(&mut self) -> &mut Wait {
        match self {
            Self::Closed { wait }
            | Self::Closing { wait, .. }
            | Self::Lingering { wait }
            | Self::Locked { wait }
            | Self::Open { wait }
            | Self::Opening { wait, .. }
            | Self::Placed { wait }
            | Self::Slammed { wait }
            | Self::Slamming { wait, .. }
            | Self::Standing { wait }
            | Self::Starting { wait }
            | Self::Unseen { wait }
            | Self::Wall { wait } => wait,
        }
    }

    #[must_use]
    pub const fn shown(self) -> bool {
        match self {
            Self::Closed { .. }
            | Self::Closing { .. }
            | Self::Opening { .. }
            | Self::Placed { .. }
            | Self::Slammed { .. }
            | Self::Slamming { .. }
            | Self::Standing { .. } => true,
            Self::Lingering { .. }
            | Self::Locked { .. }
            | Self::Open { .. }
            | Self::Starting { .. }
            | Self::Unseen { .. }
            | Self::Wall { .. } => false,
        }
    }

    #[must_use]
    pub const fn solid(self) -> bool {
        match self {
            Self::Closed { .. }
            | Self::Closing { .. }
            | Self::Locked { .. }
            | Self::Opening { .. }
            | Self::Placed { .. }
            | Self::Slammed { .. }
            | Self::Slamming { .. }
            | Self::Wall { .. } => true,
            Self::Lingering { .. }
            | Self::Open { .. }
            | Self::Standing { .. }
            | Self::Starting { .. }
            | Self::Unseen { .. } => false,
        }
    }

    #[must_use]
    pub const fn drawn_with_ridley(self) -> bool {
        matches!(self, Self::Slammed { .. } | Self::Locked { .. })
    }
}
