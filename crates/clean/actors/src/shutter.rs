use core::num::Wrapping;

use serde::{Deserialize, Serialize};
use sound::{CueAllowance, CueId, Offer, OfferPermission};
use types::{Hitbox, Pair, Px, Radius};

use crate::ceres::HerPresence;
use crate::population::exchange::{SupplementaryEntry, SupplementaryRefused};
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

/// The Shutter family's own slot, held as the plain places it fills.
///
/// A checkpoint saves the occupants alone, so an empty room saves as an empty
/// list rather than as a vacant place, which TOML cannot write. Loading puts
/// them back through the same capacity check admission uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Vec<Shutter>", into = "Vec<Shutter>")]
pub(crate) struct ShutterSlots {
    places: [Option<Shutter>; SHUTTER_SLOTS],
}

impl ShutterSlots {
    pub(crate) const fn empty() -> Self {
        Self {
            places: [None; SHUTTER_SLOTS],
        }
    }

    pub(crate) fn admit(centres: Vec<Pair<Px>>) -> Result<Self, SupplementaryRefused> {
        Self::holding(centres.into_iter().map(Shutter::placed).collect())
    }

    /// The slot filled with these occupants in order, or refused when they
    /// outnumber it.
    fn holding(occupants: Vec<Shutter>) -> Result<Self, SupplementaryRefused> {
        if occupants.len() > SHUTTER_SLOTS {
            return Err(SupplementaryRefused {
                family: SupplementaryEntry::Shutter,
            });
        }
        let mut slots = Self::empty().slots();
        slots.replace(occupants);
        Ok(Self::from(&slots))
    }

    pub(crate) fn occupants(&self) -> impl Iterator<Item = Shutter> + '_ {
        self.places.iter().flatten().copied()
    }

    pub(crate) fn blocking(&self) -> impl Iterator<Item = Hitbox> + '_ {
        self.occupants().filter_map(Shutter::hitbox)
    }

    pub(crate) fn turn(self, presence: HerPresence, deferred: &mut Vec<Offer>) -> Self {
        let mut slots = self.slots();
        slots.take_turns(|_, shutter| Turned::alone(Some(shutter.turn(presence, deferred))));
        Self::from(&slots)
    }

    const fn slots(self) -> Slots<Shutter, SHUTTER_SLOTS> {
        Slots::restored(SHUTTER_FAMILY, self.places)
    }
}

impl TryFrom<Vec<Shutter>> for ShutterSlots {
    type Error = SupplementaryRefused;

    fn try_from(occupants: Vec<Shutter>) -> Result<Self, Self::Error> {
        Self::holding(occupants)
    }
}

impl From<ShutterSlots> for Vec<Shutter> {
    fn from(slots: ShutterSlots) -> Self {
        slots.occupants().collect()
    }
}

impl From<&Slots<Shutter, SHUTTER_SLOTS>> for ShutterSlots {
    fn from(slots: &Slots<Shutter, SHUTTER_SLOTS>) -> Self {
        Self {
            places: *slots.places(),
        }
    }
}
