use serde::{Deserialize, Serialize};

use crate::{Flip, Look, MetAs};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomCell {
    pub kind: CellKind,
    pub mark: Mark,
    pub look: Look,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DoorMark {
    pub door: DoorPlace,
    pub flag: bool,
}

const LAST_DOOR_PLACE: u16 = 127;

bounded_quantity! {
    pub struct DoorPlace(Bounded<u8, 0, LAST_DOOR_PLACE>) as u8;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlopeMark {
    pub shape: ShapeNumber,
    pub flip: Flip,
    pub flag: bool,
}

macro_rules! shape_count {
    ($width:ty) => {{
        const COUNT: $width = 32;
        COUNT
    }};
}

pub const SHAPE_COUNT: usize = shape_count!(usize);

const LAST_SHAPE: u16 = shape_count!(u16) - 1;

bounded_quantity! {
    pub struct ShapeNumber(Bounded<u8, 0, LAST_SHAPE>) as u8;
}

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
