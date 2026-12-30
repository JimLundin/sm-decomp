use serde::{Deserialize, Serialize};

use crate::{Look, MetAs, Quarter, Slope};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomCell {
    pub kind: CellKind,
    pub mark: Mark,
    pub look: Look,
}

impl RoomCell {
    pub const fn resurface(&mut self, kind: CellKind, look: Look) {
        self.kind = kind;
        self.look = look;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CellKind {
    Air,
    AirWithSpikes,
    Door,
    GrappleBlock,
    PlainAir,
    Reacting(ReactingKind),
    Slope,
    Solid,
    Spikes,
    StandIn(StandInWay),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReactingKind {
    pub reacts_to: ReactsTo,
    pub body: ReactingBody,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReactsTo {
    Bombs,
    Shots,
    Touches,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReactingBody {
    Air,
    Block,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StandInWay {
    Across,
    Down,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mark {
    Number(u8),
    Door(DoorMark),
    Slope(SlopeMark),
    Reach(i8),
    Reacting(ReactingMark),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DoorMark {
    pub door: DoorPlace,
    pub flag: RoomMarkFlag,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct DoorPlace(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlopeMark {
    pub geometry: TerrainGeometry,
    pub flag: RoomMarkFlag,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RoomMarkFlag {
    #[default]
    Clear,
    Set,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TerrainGeometry {
    Quarters([[Quarter; 2]; 2]),
    Surface(Slope),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ShapeNumber(pub u16);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReactingMark {
    pub number: u8,
    pub means: MarkMeaning,
    pub inside: Inside,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MarkMeaning {
    Reaction(ReactionName),
    Scroll,
    Nothing(MetAs),
    Inert,
    Other(OtherMetAs),
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ReactionName(pub String);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OtherMetAs {
    NoFamily,
    Crumble,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Inside {
    HoldsNoPlace,
    HoldsPlace,
}

#[cfg(test)]
mod tests;
