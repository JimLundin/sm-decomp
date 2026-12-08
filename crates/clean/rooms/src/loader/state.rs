use serde::{Deserialize, Serialize};
use session::progress::Version;
use types::DoorwayId;

use crate::loader::request::{RoomId, RoomLoadRequest};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LoadKind {
    Passage(DoorwayId),
    Start(RoomLoadRequest),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomVersion {
    pub room: RoomId,
    pub version: Version,
}

/// With the room's contents, whether the families have answered the population given them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FamiliesStand {
    Awaited,
    Answered,
}

/// How much of the room is ready: at a passage, the calls the load has answered; a start goes
/// from nothing to its contents in one turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LoadReady {
    Nothing,
    LinesGone,
    RoomBuilt(RoomVersion),
    Tiles(RoomVersion),
    Contents {
        destination: RoomVersion,
        families: FamiliesStand,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomLoadState {
    pub kind: LoadKind,
    pub ready: LoadReady,
}

impl LoadReady {
    #[must_use]
    pub const fn destination(self) -> Option<RoomVersion> {
        match self {
            Self::Nothing | Self::LinesGone => None,
            Self::RoomBuilt(destination)
            | Self::Tiles(destination)
            | Self::Contents { destination, .. } => Some(destination),
        }
    }
}

impl RoomLoadState {
    #[must_use]
    pub const fn new(kind: LoadKind) -> Self {
        Self {
            kind,
            ready: LoadReady::Nothing,
        }
    }
}
