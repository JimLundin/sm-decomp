use super::art::{AffineTileIndex, Colour};
use types::Pair;

pub const MAP_SIDE: u8 = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PathPicture {
    pub shift: Pair<i16>,
    pub zoom: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MapPatch {
    pub first: Pair<u8>,
    pub tiles: Vec<AffineTileIndex>,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Art {
    pub baby: [Vec<MapPatch>; 3],
    pub wings: [Vec<MapPatch>; 2],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Flyby {
    pub path: Vec<PathPicture>,
    pub body: [[Colour; 15]; 9],
    pub art: Art,
}
