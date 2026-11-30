use std::collections::BTreeMap;

use types::SlopeFactor;
use types::room_cell::{DoorPlace, ReactionName, SHAPE_COUNT, ShapeNumber};
use types::serde::{Deserialize, Serialize};

use crate::reactions::Reaction;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde")]
pub struct RoomContent {
    pub reactions: BTreeMap<ReactionName, Reaction>,
    pub doors: Vec<DoorLeads>,
    pub slopes: SlopeShapes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde")]
pub enum DoorLeads {
    ToAnotherRoom,
    Nowhere,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde")]
pub struct SlopeShapes(pub [SlopeShape; SHAPE_COUNT]);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde")]
pub enum SlopeShape {
    Square([[bool; 2]; 2]),
    Surface {
        depths: [SurfaceDepth; 16],
        factor: SlopeFactor,
    },
}

const DEEPEST: u8 = 31;

#[derive(Deserialize)]
#[serde(crate = "types::serde", rename = "SurfaceDepth")]
struct SavedSurfaceDepth(u8);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde", try_from = "SavedSurfaceDepth")]
pub struct SurfaceDepth(u8);

impl SurfaceDepth {
    #[must_use]
    pub const fn new(pixels: u8) -> Option<Self> {
        if pixels <= DEEPEST {
            Some(Self(pixels))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }
}

impl TryFrom<SavedSurfaceDepth> for SurfaceDepth {
    type Error = &'static str;

    fn try_from(saved: SavedSurfaceDepth) -> Result<Self, Self::Error> {
        Self::new(saved.0).ok_or("a surface column's depth is 0 to 31 pixels")
    }
}

impl RoomContent {
    #[must_use]
    pub fn reaction(&self, name: &ReactionName) -> Option<&Reaction> {
        self.reactions.get(name)
    }

    #[must_use]
    pub fn door(&self, place: DoorPlace) -> Option<DoorLeads> {
        self.doors.get(usize::from(place.get())).copied()
    }

    #[must_use]
    pub fn slope(&self, shape: ShapeNumber) -> Option<SlopeShape> {
        self.slopes.0.get(usize::from(shape.get())).copied()
    }
}
