use render::{Colour, ColourInRow, SpriteRow};
use shared_random::RandomNumber;
use types::{Pair, Px};

use crate::ceres::actors::StationProgress;
use crate::ceres::entry::CeresEntry;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Species(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ActorSlot(pub usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActorFamily {
    Ceres(CeresEntry),
    Other(Species),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PopulationEntry {
    pub slot: ActorSlot,
    pub family: ActorFamily,
    pub place: Pair<Px>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Population {
    pub entries: Vec<PopulationEntry>,
    pub station: StationProgress,
    pub random: RandomNumber,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ColourRun {
    pub row: SpriteRow,
    pub from: ColourInRow,
    pub colours: Vec<Colour>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PopulationReply {
    pub colours: Vec<ColourRun>,
    pub random: RandomNumber,
}
