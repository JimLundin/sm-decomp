use crate::bosses::ridley::fight::RibLook;
use serde::{Deserialize, Serialize};
use types::bounded::Bounded;
use types::bounded_quantity;

const REVEAL_PERIOD: u16 = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RibBeat {
    Closed,
    Opening,
    Wide,
    Closing,
}

impl RibBeat {
    const fn reveal(self) -> (RibLook, Self) {
        match self {
            Self::Closed => (RibLook::Closed, Self::Opening),
            Self::Opening => (RibLook::PartlyOpen, Self::Wide),
            Self::Wide => (RibLook::Wide, Self::Closing),
            Self::Closing => (RibLook::PartlyOpen, Self::Closed),
        }
    }
}

bounded_quantity! {
    pub struct RibWait(Bounded<u8, 1, REVEAL_PERIOD>) as u8;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FightRibs {
    pub beat: RibBeat,
    pub remaining: RibWait,
}

impl FightRibs {
    pub const PLACED: Self = Self {
        beat: RibBeat::Closed,
        remaining: RibWait(Bounded::LOWEST),
    };

    pub(crate) const fn run(&mut self) -> Option<RibLook> {
        if let Some(left) = RibWait::admitted(self.remaining.0.predecessor()) {
            self.remaining = left;
            return None;
        }
        let (look, next) = self.beat.reveal();
        self.beat = next;
        self.remaining = RibWait(Bounded::HIGHEST);
        Some(look)
    }
}
