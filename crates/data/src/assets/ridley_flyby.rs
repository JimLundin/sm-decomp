use super::InvalidContent;
use super::art::{AffineTileIndex, Colour};
use std::ops::Range;
use types::Pair;

pub const MAP_SIDE: u8 = 128;
pub const BABY_PATCHES: usize = 2;
pub const WING_PATCHES: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PathPicture {
    pub shift: Pair<i16>,
    pub zoom: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MapPatch {
    pub first: Pair<u8>,
    pub tiles: Vec<AffineTileIndex>,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Art {
    pub baby: [Vec<MapPatch>; 3],
    pub wings: [Vec<MapPatch>; 2],
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Flyby {
    pub path: Vec<PathPicture>,
    pub body: [[Colour; 15]; 9],
    pub art: Art,
}

impl MapPatch {
    #[must_use]
    pub fn span(&self) -> Option<Range<usize>> {
        let side = usize::from(MAP_SIDE);
        let x = usize::from(self.first.x);
        let y = usize::from(self.first.y);
        let start = y.wrapping_mul(side).wrapping_add(x);
        let end = start.checked_add(self.tiles.len())?;
        if x < side && y < side && end <= side.wrapping_mul(side) && start != end {
            Some(start..end)
        } else {
            None
        }
    }
}

fn is_incomplete(patches: &[MapPatch], count: usize) -> bool {
    patches.len() != count || patches.iter().any(|patch| patch.span().is_none())
}

fn missing(looks: &[Vec<MapPatch>], count: usize) -> Option<usize> {
    looks
        .iter()
        .position(|patches| is_incomplete(patches, count))
}

impl Art {
    pub(super) fn validate(&self) -> Result<(), InvalidContent> {
        match missing(&self.baby, BABY_PATCHES) {
            Some(index) => Err(InvalidContent::FlybyBaby(index)),
            None => match missing(&self.wings, WING_PATCHES) {
                Some(index) => Err(InvalidContent::FlybyWings(index)),
                None => Ok(()),
            },
        }
    }
}
