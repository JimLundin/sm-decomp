use crate::spritemap::Spritemap;
use core::num::NonZeroU16;
pub use scenes::discovery::state::{Coord, Offset, RoomPoint};
pub use types::Pair;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame {
    pub picture: u16,
    pub hold: NonZeroU16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clip {
    pub first: Frame,
    pub rest: Vec<Frame>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Flight {
    pub picture: u16,
    pub drift: Offset,
    pub path: Vec<Offset>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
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
