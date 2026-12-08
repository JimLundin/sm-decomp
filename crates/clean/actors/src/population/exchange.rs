use render::{Colour, ColourOwner};
use serde::{Deserialize, Serialize};
use shared_random::RandomNumber;
use types::{Pair, Px};

use crate::ceres::actors::StationProgress;
use crate::ceres::entry::CeresEntry;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Species(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActorFamily {
    Ceres(CeresEntry),
    Other(Species),
}

impl ActorFamily {
    #[must_use]
    pub const fn ceres(self) -> Option<CeresEntry> {
        match self {
            Self::Ceres(entry) => Some(entry),
            Self::Other(_) => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PopulationEntry {
    pub family: ActorFamily,
    pub place: Pair<Px>,
}

/// A room's population, given once and whole. The entries' order is the order the actors take
/// their turns and draw from the shared random sequence.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Population {
    pub entries: Vec<PopulationEntry>,
    pub station: StationProgress,
    pub random: RandomNumber,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FamilyEntry<E> {
    pub entry: E,
    pub place: Pair<Px>,
}

impl Population {
    /// One family's entries, in the population's order.
    #[must_use]
    pub fn entries_of<E>(&self, family: fn(ActorFamily) -> Option<E>) -> Vec<FamilyEntry<E>> {
        self.entries
            .iter()
            .filter_map(|given| {
                family(given.family).map(|entry| FamilyEntry {
                    entry,
                    place: given.place,
                })
            })
            .collect()
    }
}

/// A family's own colours, laid over the set of the owner they name from its first seen colour:
/// a set's first colour is never seen, so a run names none.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColourRun {
    pub over: ColourOwner,
    pub colours: Vec<Colour>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PopulationReply {
    pub colours: Vec<ColourRun>,
    pub random: RandomNumber,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FamiliesAnswer {
    Reply(PopulationReply),
    Unsupported,
}
