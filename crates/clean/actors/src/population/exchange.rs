use serde::{Deserialize, Serialize};
use shared_random::RandomNumber;
use sound::MusicRequest;
use types::{Pair, Px, Side};

use crate::colour::ColourRun;
use crate::vent::VentMount;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Species(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActorFamily {
    Door(Side),
    RidleyDoor,
    ShaftDoor,
    GetawayWall(Side),
    ShaftOverlay,
    Vent(VentMount),
    Ridley,
    Shutter,
    Other {
        species: Species,
        parameters: [u16; 2],
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PopulationEntry {
    pub family: ActorFamily,
    pub place: Pair<Px>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Population {
    pub entries: Vec<PopulationEntry>,
    pub random: RandomNumber,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PopulationReply {
    pub colours: Vec<ColourRun>,
    pub draws: u16,
    pub music: Vec<MusicRequest>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FamiliesAnswer {
    Reply(PopulationReply),
    Unsupported,
}
