use core::num::Wrapping;

use serde::{Deserialize, Serialize};
use sound::{CueId, EffectOccasion, EffectOffer};
use types::{Hitbox, Pair, Px, Radius};

use crate::population::roster::HerPresence;
use crate::slots::{self, Placement, Slot, Slots, TurnOrder, Turned};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ShutterCapacity;

impl core::fmt::Display for ShutterCapacity {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter.write_str("the population holds more Shutter entries than their slots")
    }
}

const SHUTTER_SLOTS: usize = 1;
const BLOCKING_RADIUS: Px = Wrapping(8);

const SHUTTER_FAMILY: slots::Family = slots::Family {
    placement: Placement::LowestFree,
    turns: TurnOrder::Ascending,
};

const DOOR_CLICK: EffectOffer = EffectOffer::new(CueId::Door, EffectOccasion::ShutterOpening);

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

    fn turn(self, presence: HerPresence, deferred: &mut Vec<EffectOffer>) -> Self {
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

    pub(crate) fn admit(centres: Vec<Pair<Px>>) -> Result<Self, ShutterCapacity> {
        Self::holding(centres.into_iter().map(Shutter::placed).collect())
    }

    fn holding(occupants: Vec<Shutter>) -> Result<Self, ShutterCapacity> {
        if occupants.len() > SHUTTER_SLOTS {
            Err(ShutterCapacity)
        } else {
            let mut slots = Self::empty().slots();
            slots.replace(occupants);
            Ok(Self::from(&slots))
        }
    }

    pub(crate) fn occupants(
        &self,
    ) -> core::iter::Copied<core::iter::Flatten<core::slice::Iter<'_, Option<Shutter>>>> {
        self.places.iter().flatten().copied()
    }

    pub(crate) fn blocking(self) -> Vec<Hitbox> {
        self.occupants().filter_map(Shutter::hitbox).collect()
    }

    pub(crate) fn turn(self, presence: HerPresence, deferred: &mut Vec<EffectOffer>) -> Self {
        let mut slots = self.slots();
        for slot in slots.turn_order() {
            turn_slot(&mut slots, slot, presence, deferred);
        }
        Self::from(&slots)
    }

    const fn slots(self) -> Slots<Shutter, SHUTTER_SLOTS> {
        Slots::restored(SHUTTER_FAMILY, self.places)
    }
}

fn turn_slot(
    slots: &mut Slots<Shutter, SHUTTER_SLOTS>,
    slot: Slot,
    presence: HerPresence,
    deferred: &mut Vec<EffectOffer>,
) {
    if let Some(shutter) = slots.take(slot) {
        slots.settle(slot, Turned::alone(Some(shutter.turn(presence, deferred))));
    }
}

impl TryFrom<Vec<Shutter>> for ShutterSlots {
    type Error = ShutterCapacity;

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
        let &places = slots.places();
        Self { places }
    }
}
