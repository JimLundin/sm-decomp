use core::num::Wrapping;

use serde::{Deserialize, Serialize};
use sound::{CueId, EffectOccasion, EffectOffer};
use types::{Hitbox, Pair, Px, Radius};

use crate::population::roster::SamusPresence;
use crate::refusal::ActorContentError;
use crate::slots::{self, Placement, Slots, TurnOrder, Turned};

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

    const fn opening(self, presence: SamusPresence) -> Option<EffectOffer> {
        match (presence, self.state) {
            (SamusPresence::InTheRoom, ShutterState::Closed) => Some(DOOR_CLICK),
            (SamusPresence::InTheRoom, ShutterState::Open) | (SamusPresence::InPassage, _) => None,
        }
    }

    const fn turn(self, presence: SamusPresence) -> Self {
        match self.opening(presence) {
            Some(_) => Self {
                state: ShutterState::Open,
                ..self
            },
            None => self,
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

    pub(crate) fn admit(centres: Vec<Pair<Px>>) -> Result<Self, ActorContentError> {
        Self::holding(centres.into_iter().map(Shutter::placed).collect())
    }

    fn holding(occupants: Vec<Shutter>) -> Result<Self, ActorContentError> {
        if occupants.len() > SHUTTER_SLOTS {
            Err(ActorContentError::ShutterCapacity)
        } else {
            let mut slots = Self::empty().slots();
            slots.replace(occupants);
            Ok(Self::from(&slots))
        }
    }

    pub(crate) fn occupants(&self) -> impl Iterator<Item = Shutter> {
        self.places.iter().flatten().copied()
    }

    pub(crate) fn blocking(self) -> Vec<Hitbox> {
        self.occupants().filter_map(Shutter::hitbox).collect()
    }

    pub(crate) fn clicks(self, presence: SamusPresence) -> Vec<EffectOffer> {
        self.occupants()
            .filter_map(|shutter| shutter.opening(presence))
            .collect()
    }

    pub(crate) fn turn(self, presence: SamusPresence) -> Self {
        let mut slots = self.slots();
        slots.take_turns(|_, shutter| Turned::alone(Some(shutter.turn(presence))));
        Self::from(&slots)
    }

    const fn slots(self) -> Slots<Shutter, SHUTTER_SLOTS> {
        Slots::restored(SHUTTER_FAMILY, self.places)
    }
}

impl TryFrom<Vec<Shutter>> for ShutterSlots {
    type Error = ActorContentError;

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
