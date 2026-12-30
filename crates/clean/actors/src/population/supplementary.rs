use serde::{Deserialize, Serialize};
use sound::EffectOffer;
use types::Hitbox;

use crate::population::exchange::{ActorFamily, Population};
use crate::population::roster::SamusPresence;
use crate::shutter::{Shutter, ShutterSlots};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SupplementaryActors {
    shutters: ShutterSlots,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SupplementaryActor {
    Shutter(Shutter),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SupplementaryTurn {
    pub candidate: SupplementaryActors,
    pub blocking: Vec<Hitbox>,
    pub deferred: Vec<EffectOffer>,
}

impl SupplementaryActors {
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            shutters: ShutterSlots::empty(),
        }
    }

    pub(super) fn admit(population: &Population) -> Option<Self> {
        let centres = population
            .entries
            .iter()
            .filter(|entry| entry.family == ActorFamily::Shutter)
            .map(|entry| entry.place)
            .collect();
        Some(Self {
            shutters: ShutterSlots::admit(centres).ok()?,
        })
    }

    pub const fn accept(&mut self, candidate: Option<Self>) {
        if let Some(proposed) = candidate {
            self.shutters = proposed.shutters;
        }
    }

    pub fn occupants(&self) -> impl Iterator<Item = SupplementaryActor> {
        self.shutters.occupants().map(SupplementaryActor::Shutter)
    }

    #[must_use]
    pub fn blocking(&self) -> Vec<Hitbox> {
        self.shutters.blocking()
    }

    #[must_use]
    pub fn turn(&self, presence: SamusPresence) -> SupplementaryTurn {
        let blocking = match presence {
            SamusPresence::InTheRoom => self.blocking(),
            SamusPresence::InPassage => Vec::new(),
        };
        let deferred = self.shutters.clicks(presence);
        let candidate = Self {
            shutters: self.shutters.turn(presence),
        };
        SupplementaryTurn {
            candidate,
            blocking,
            deferred,
        }
    }
}
