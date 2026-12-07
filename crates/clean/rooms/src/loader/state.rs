use serde::{Deserialize, Serialize};
use session::progress::Version;
use types::DoorwayId;
use types::program::{At, Cursor, Frames, StepIndex};

use crate::intro_rooms::state::RoomStart;
use crate::loader::request::{Entrance, RoomLoadProgress, RoomLoadRequest};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LoadKind {
    Passage(DoorwayId),
    Start(RoomLoadRequest),
    Flashback(RoomStart),
}

impl LoadKind {
    #[must_use]
    pub const fn entrance(self) -> Option<Entrance> {
        match self {
            Self::Passage(doorway) => Some(Entrance::Doorway(doorway)),
            Self::Start(request) => Some(request.entrance),
            Self::Flashback(_) => None,
        }
    }

    #[must_use]
    pub const fn doorway(self) -> Option<DoorwayId> {
        match self.entrance() {
            Some(Entrance::Doorway(doorway)) => Some(doorway),
            Some(Entrance::Place(_)) | None => None,
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "Version")]
enum SavedVersion {
    Conditional(usize),
    Default,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChosenVersion(#[serde(with = "SavedVersion")] pub Version);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomLoadState {
    pub kind: LoadKind,
    pub version: Option<ChosenVersion>,
    pub cursor: Option<Cursor>,
    pub reached: RoomLoadProgress,
}

const FIRST_STEP: Cursor = Cursor {
    at: At::Before(StepIndex(0)),
    hold: Frames::ONE,
    counter: None,
};

impl RoomLoadState {
    #[must_use]
    pub const fn new(kind: LoadKind) -> Self {
        Self {
            kind,
            version: None,
            cursor: Some(FIRST_STEP),
            reached: RoomLoadProgress::Setup,
        }
    }
}
