use core::num::NonZeroUsize;

use serde::{Deserialize, Serialize};
use types::DoorwayId;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct RoomId(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct StartPlace(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Entrance {
    Doorway(DoorwayId),
    Place(StartPlace),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomLoadRequest {
    pub room: RoomId,
    pub entrance: Entrance,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoomLoadProgress {
    Setup,
    Gone(NonZeroUsize),
    Graphics,
    Done,
}

impl RoomLoadProgress {
    #[must_use]
    pub const fn has_graphics(self) -> bool {
        match self {
            Self::Setup | Self::Gone(_) => false,
            Self::Graphics | Self::Done => true,
        }
    }
}
