//! The room's imported content, which the room's loading supplies and which holds while the room
//! lasts: its reactions (spec §2), whether each of its doors leads to another room (`DoorCells`)
//! and its slope shapes (`SlopeCells`). What it holds is game content; the model only reads it.

use std::collections::BTreeMap;

use types::SlopeFactor;
use types::room_cell::{DoorPlace, ReactionName, SHAPE_COUNT, ShapeNumber};
use types::serde::{Deserialize, Serialize};

use crate::reactions::Reaction;

/// The room's imported content.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde")]
pub struct RoomContent {
    /// The room's reactions, by the name the marks that name them give.
    pub reactions: BTreeMap<ReactionName, Reaction>,
    /// For each place among the room's doors, from 0, where its door leads.
    pub doors: Vec<DoorLeads>,
    /// The room's slope shapes, one for each shape a slope cell's mark can name.
    pub slopes: SlopeShapes,
}

/// Where a door leads (R1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde")]
pub enum DoorLeads {
    /// To another room.
    ToAnotherRoom,
    /// Nowhere: it stops her (a lift's way out, whose signal is R1's).
    Nowhere,
}

/// The room's slope shapes, by their number: `shapes.0[n]` is shape `n`, 0 to 31.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde")]
pub struct SlopeShapes(pub [SlopeShape; SHAPE_COUNT]);

/// A slope shape (`SlopeCells`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde")]
pub enum SlopeShape {
    /// Four 8 px quarters, upper row then lower, each left then right, `true` where solid.
    Square([[bool; 2]; 2]),
    /// A sloped surface.
    Surface {
        /// For each of its 16 pixel columns, the first at its left edge, its depth from the open
        /// side.
        depths: [SurfaceDepth; 16],
        /// Its walk factor, in 1/256ths.
        factor: SlopeFactor,
    },
}

/// The deepest a surface's column may be: 31 pixels.
const DEEPEST: u8 = 31;

/// A surface column's depth as it is saved, which loads only through `SurfaceDepth::new`.
#[derive(Deserialize)]
#[serde(crate = "types::serde", rename = "SurfaceDepth")]
struct SavedSurfaceDepth(u8);

/// A surface column's depth from its open side, 0 to 31 pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde", try_from = "SavedSurfaceDepth")]
pub struct SurfaceDepth(u8);

impl SurfaceDepth {
    /// The depth `pixels`, if a shape may hold it (0 to 31).
    #[must_use]
    pub const fn new(pixels: u8) -> Option<Self> {
        if pixels <= DEEPEST {
            Some(Self(pixels))
        } else {
            None
        }
    }

    /// Its pixels.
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
    /// The reaction a mark names, if the room has it. The room's loading refuses a room with a
    /// mark that names none (R2), so the model meets none; it then treats the mark as naming
    /// nothing that reacts.
    #[must_use]
    pub fn reaction(&self, name: &ReactionName) -> Option<&Reaction> {
        self.reactions.get(name)
    }

    /// `DoorCells`: where the door at `place` leads; none for a place past the room's doors.
    #[must_use]
    pub fn door(&self, place: DoorPlace) -> Option<DoorLeads> {
        self.doors.get(usize::from(place.get())).copied()
    }

    /// `SlopeCells`: the shape a slope cell's mark names. The table holds one for every number a
    /// mark can name, so there always is one.
    #[must_use]
    pub fn slope(&self, shape: ShapeNumber) -> Option<SlopeShape> {
        self.slopes.0.get(usize::from(shape.get())).copied()
    }
}
