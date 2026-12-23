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
    const fn reveal(self) -> RibTurn {
        match self {
            Self::Closed => RibTurn {
                look: RibLook::Closed,
                beat: Self::Opening,
            },
            Self::Opening => RibTurn {
                look: RibLook::PartlyOpen,
                beat: Self::Wide,
            },
            Self::Wide => RibTurn {
                look: RibLook::Wide,
                beat: Self::Closing,
            },
            Self::Closing => RibTurn {
                look: RibLook::PartlyOpen,
                beat: Self::Closed,
            },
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
        let RibWait(remaining) = self.remaining;
        match RibWait::admitted(remaining.predecessor()) {
            Some(left) => {
                self.remaining = left;
                None
            }
            None => {
                let turn = self.beat.reveal();
                self.beat = turn.beat;
                self.remaining = RibWait(Bounded::HIGHEST);
                Some(turn.look)
            }
        }
    }
}

struct RibTurn {
    look: RibLook,
    beat: RibBeat,
}
