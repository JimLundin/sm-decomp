use serde::{Deserialize, Serialize};
use sound::EffectOffer;
use types::Hitbox;

use crate::population::exchange::{ActorFamily, Population};
use crate::population::roster::HerPresence;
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

    #[must_use]
    pub fn occupants(&self) -> Vec<SupplementaryActor> {
        self.shutters
            .occupants()
            .map(SupplementaryActor::Shutter)
            .collect()
    }

    #[must_use]
    pub fn blocking(&self) -> Vec<Hitbox> {
        self.shutters.blocking()
    }

    #[must_use]
    pub fn turn(&self, presence: HerPresence) -> SupplementaryTurn {
        let blocking = match presence {
            HerPresence::InTheRoom => self.blocking(),
            HerPresence::InPassage => Vec::new(),
        };
        let mut deferred = Vec::new();
        let candidate = Self {
            shutters: self.shutters.turn(presence, &mut deferred),
        };
        SupplementaryTurn {
            candidate,
            blocking,
            deferred,
        }
    }
}
