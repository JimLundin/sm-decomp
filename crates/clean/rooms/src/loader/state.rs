use serde::{Deserialize, Serialize};
use session::progress::Version;
use types::DoorwayId;
use types::program::{At, Cursor, Frames, StepIndex};

use crate::loader::request::{RoomId, RoomLoadProgress, RoomLoadRequest};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LoadKind {
    Passage(DoorwayId),
    Start(RoomLoadRequest),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Destination {
    pub room: RoomId,
    pub version: Version,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActorsPart {
    pub reached: RoomLoadProgress,
    pub given: usize,
    pub awaiting_reply: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomLoadState {
    pub kind: LoadKind,
    pub destination: Option<Destination>,
    pub cursor: Option<Cursor>,
    pub actors: ActorsPart,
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
            destination: None,
            cursor: Some(FIRST_STEP),
            actors: ActorsPart {
                reached: RoomLoadProgress::Setup,
                given: 0,
                awaiting_reply: false,
            },
        }
    }
}
