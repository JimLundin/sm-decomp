use render::{Colour, ColourInRow, SpriteRow};
use serde::{Deserialize, Serialize};
use shared_random::RandomNumber;
use types::{Pair, Px};

use crate::ceres::actors::StationProgress;
use crate::ceres::entry::CeresEntry;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Species(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ActorSlot(pub usize);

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

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Population {
    pub first: ActorSlot,
    pub entries: Vec<PopulationEntry>,
    pub station: StationProgress,
    pub random: RandomNumber,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FamilyEntry<E> {
    pub slot: ActorSlot,
    pub entry: E,
    pub place: Pair<Px>,
}

impl Population {
    pub fn slotted(&self) -> impl Iterator<Item = (ActorSlot, &PopulationEntry)> {
        (self.first.0..).map(ActorSlot).zip(&self.entries)
    }

    #[must_use]
    pub fn entries_of<E>(&self, family: fn(ActorFamily) -> Option<E>) -> Vec<FamilyEntry<E>> {
        self.slotted()
            .filter_map(|(slot, given)| {
                family(given.family).map(|entry| FamilyEntry {
                    slot,
                    entry,
                    place: given.place,
                })
            })
            .collect()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColourRun {
    pub row: SpriteRow,
    pub from: ColourInRow,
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
