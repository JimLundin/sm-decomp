use crate::spritemap::Spritemap;
use core::num::NonZeroU16;
pub use types::Pair;
pub use types::discovery::{Coord, Offset, RoomPoint};

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame {
    pub picture: u16,
    pub hold: NonZeroU16,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Clip {
    pub first: Frame,
    pub rest: Vec<Frame>,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Flight {
    pub picture: u16,
    pub drift: Offset,
    pub path: Vec<Offset>,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Scene {
    pub drawings: Vec<Spritemap>,
    pub home: RoomPoint,
    pub closed: u16,
    pub hatch: Clip,
    pub release_at: u16,
    pub spent: u16,
    pub pulse: Clip,
    pub fragments: Vec<(RoomPoint, Flight)>,
    pub drops: Vec<Flight>,
    pub splash: Clip,
    pub palette: u8,
    pub hatch_sound: u8,
    pub cry: u8,
}
