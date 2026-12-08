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

impl Population {
    pub fn slotted(&self) -> impl Iterator<Item = (ActorSlot, &PopulationEntry)> {
        (self.first.0..).map(ActorSlot).zip(&self.entries)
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
