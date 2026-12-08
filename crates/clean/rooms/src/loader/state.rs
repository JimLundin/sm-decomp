use enum_map::Enum;
use serde::{Deserialize, Serialize};
use session::progress::Version;
use types::{DoorwayId, Set};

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

/// The parts of a load (§2), each named by its entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, Deserialize)]
pub enum RoomLoadPart {
    AsksMusic,
    ChoosesVersion,
    Colours,
    FetchesTiles,
    LaysOutCells,
    LetsGo,
    MapsRoom,
    PlacesActors,
    ResetsView,
    SetsUp,
}

const BUILT_PARTS: &[RoomLoadPart] = &[
    RoomLoadPart::ChoosesVersion,
    RoomLoadPart::LaysOutCells,
    RoomLoadPart::MapsRoom,
    RoomLoadPart::ResetsView,
];
const TILES_PARTS: &[RoomLoadPart] = &[RoomLoadPart::FetchesTiles];
const CONTENTS_PARTS: &[RoomLoadPart] = &[
    RoomLoadPart::AsksMusic,
    RoomLoadPart::LetsGo,
    RoomLoadPart::SetsUp,
];
/// The parts the families' answer finishes: their colours and her suit's, and the actors.
const ANSWERED_PARTS: &[RoomLoadPart] = &[RoomLoadPart::Colours, RoomLoadPart::PlacesActors];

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

    /// `PassageLoad`: the parts each answered call has made ready.
    #[must_use]
    pub fn parts(self) -> Set<RoomLoadPart> {
        let answered: &[&[RoomLoadPart]] = match self {
            Self::Nothing | Self::LinesGone => &[],
            Self::RoomBuilt(_) => &[BUILT_PARTS],
            Self::Tiles(_) => &[BUILT_PARTS, TILES_PARTS],
            Self::Contents {
                families: FamiliesStand::Awaited,
                ..
            } => &[BUILT_PARTS, TILES_PARTS, CONTENTS_PARTS],
            Self::Contents {
                families: FamiliesStand::Answered,
                ..
            } => &[BUILT_PARTS, TILES_PARTS, CONTENTS_PARTS, ANSWERED_PARTS],
        };
        answered
            .iter()
            .copied()
            .flatten()
            .map(|&part| (part, true))
            .collect()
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
