use super::art::Colour;
use types::Pair;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PathPicture {
    pub shift: Pair<i16>,
    pub zoom: u16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tiles {
    pub start: u16,
    pub low: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Flyby {
    pub path: Vec<PathPicture>,
    pub body: [[Colour; 15]; 9],
    pub baby: [Vec<Tiles>; 3],
    pub wings: [Vec<Tiles>; 2],
}
