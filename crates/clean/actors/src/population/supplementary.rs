use serde::{Deserialize, Serialize};
use sound::Offer;
use types::Hitbox;

use crate::ceres::{ActorsFrame, HerPresence};
use crate::population::exchange::{FamilyEntry, SupplementaryEntry, SupplementaryRefused};
use crate::shutter::{Shutter, ShutterSlots};

/// The room's actors of the families registered beside Ceres, each family in
/// slots of its own. They take their turns after the Ceres contribution.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SupplementaryActors {
    shutters: ShutterSlots,
}

/// One occupant of the supplementary roster, read back by its family.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SupplementaryActor {
    Shutter(Shutter),
}

/// What a supplementary turn would leave, block and ask to hear. The caller
/// commits the candidate and offers the deferred sounds together, or neither.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SupplementaryTurn {
    pub candidate: SupplementaryActors,
    pub blocking: Vec<Hitbox>,
    pub deferred: Vec<Offer>,
}

impl SupplementaryActors {
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            shutters: ShutterSlots::empty(),
        }
    }

    pub(crate) fn admit(
        entries: &[FamilyEntry<SupplementaryEntry>],
    ) -> Result<Self, SupplementaryRefused> {
        let shutters = entries
            .iter()
            .filter(|given| given.entry == SupplementaryEntry::Shutter)
            .map(|given| given.place)
            .collect();
        Ok(Self {
            shutters: ShutterSlots::admit(shutters)?,
        })
    }

    pub const fn accept(&mut self, candidate: Option<Self>) {
        if let Some(candidate) = candidate {
            *self = candidate;
        }
    }

    #[must_use]
    pub fn after_station(
        &self,
        presence: HerPresence,
        station: Option<&ActorsFrame>,
    ) -> SupplementaryTurn {
        let mut turn = self.turn(presence);
        let mut blocking = station
            .map(|frame| frame.blocking.clone())
            .unwrap_or_default();
        blocking.append(&mut turn.blocking);
        turn.blocking = blocking;
        turn
    }

    pub fn occupants(&self) -> impl Iterator<Item = SupplementaryActor> + '_ {
        self.shutters.occupants().map(SupplementaryActor::Shutter)
    }

    /// The boxes the roster's actors block with as they stand.
    #[must_use]
    pub fn blocking(&self) -> Vec<Hitbox> {
        self.shutters.blocking().collect()
    }

    /// An ordinary turn blocks with the boxes the actors start it with; a
    /// passage opportunity contributes no box.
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
