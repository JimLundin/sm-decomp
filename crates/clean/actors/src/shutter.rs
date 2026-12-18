use core::fmt;
use core::num::Wrapping;

use serde::{Deserialize, Serialize};
use sound::{CueAllowance, CueId, Offer, OfferPermission};
use types::{Hitbox, Pair, Px, Radius};

use crate::ceres::HerPresence;
use crate::population::{ActorFamily, Population};
use crate::slots::{self, Placement, Slots, TurnOrder, Turned};

const SHUTTER_SLOTS: usize = 1;
const BLOCKING_RADIUS: Px = Wrapping(8);

const SHUTTER_FAMILY: slots::Family = slots::Family {
    placement: Placement::LowestFree,
    turns: TurnOrder::Ascending,
};

const DOOR_CLICK: Offer = Offer {
    cue: CueId::Door,
    allowance: CueAllowance::One,
    permission: OfferPermission::Enabled,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShutterState {
    Closed,
    Open,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shutter {
    pub centre: Pair<Px>,
    pub state: ShutterState,
}

impl Shutter {
    #[must_use]
    pub const fn placed(centre: Pair<Px>) -> Self {
        Self {
            centre,
            state: ShutterState::Closed,
        }
    }

    #[must_use]
    pub const fn hitbox(self) -> Option<Hitbox> {
        match self.state {
            ShutterState::Closed => Some(Hitbox {
                centre: self.centre,
                radius: Radius {
                    x: BLOCKING_RADIUS,
                    y: BLOCKING_RADIUS,
                },
            }),
            ShutterState::Open => None,
        }
    }

    fn turn(self, presence: HerPresence, deferred: &mut Vec<Offer>) -> Self {
        match (presence, self.state) {
            (HerPresence::InTheRoom, ShutterState::Closed) => {
                deferred.push(DOOR_CLICK);
                Self {
                    state: ShutterState::Open,
                    ..self
                }
            }
            (HerPresence::InTheRoom, ShutterState::Open) | (HerPresence::InPassage, _) => self,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SecondShutter;

impl fmt::Display for SecondShutter {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("the population holds a second Shutter")
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    from = "[Option<Shutter>; SHUTTER_SLOTS]",
    into = "[Option<Shutter>; SHUTTER_SLOTS]"
)]
pub struct ShutterSlots {
    slots: Slots<Shutter, SHUTTER_SLOTS>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShutterTurn {
    pub candidate: ShutterSlots,
    pub blocking: Vec<Hitbox>,
    pub deferred: Vec<Offer>,
}

impl ShutterSlots {
    #[must_use]
    pub fn empty() -> Self {
        Self {
            slots: Slots::new(SHUTTER_FAMILY),
        }
    }

    pub fn admit(population: &Population) -> Result<Self, SecondShutter> {
        let shutters: Vec<Shutter> = population
            .entries
            .iter()
            .filter(|entry| entry.family == ActorFamily::Shutter)
            .map(|entry| Shutter::placed(entry.place))
            .collect();
        if shutters.len() > SHUTTER_SLOTS {
            return Err(SecondShutter);
        }
        let mut admitted = Self::empty();
        admitted.slots.replace(shutters);
        Ok(admitted)
    }

    pub fn occupied(&self) -> impl DoubleEndedIterator<Item = (slots::Slot, &Shutter)> {
        self.slots.occupied()
    }

    #[must_use]
    pub fn blocking(&self) -> Vec<Hitbox> {
        self.occupied()
            .filter_map(|(_, shutter)| shutter.hitbox())
            .collect()
    }

    #[must_use]
    pub fn turn(&self, presence: HerPresence) -> ShutterTurn {
        let blocking = match presence {
            HerPresence::InTheRoom => self.blocking(),
            HerPresence::InPassage => Vec::new(),
        };
        let mut candidate = self.clone();
        let mut deferred = Vec::new();
        candidate
            .slots
            .take_turns(|_, shutter| Turned::alone(Some(shutter.turn(presence, &mut deferred))));
        ShutterTurn {
            candidate,
            blocking,
            deferred,
        }
    }
}

impl From<[Option<Shutter>; SHUTTER_SLOTS]> for ShutterSlots {
    fn from(places: [Option<Shutter>; SHUTTER_SLOTS]) -> Self {
        Self {
            slots: Slots::restored(SHUTTER_FAMILY, places),
        }
    }
}

impl From<ShutterSlots> for [Option<Shutter>; SHUTTER_SLOTS] {
    fn from(shutters: ShutterSlots) -> Self {
        *shutters.slots.places()
    }
}
