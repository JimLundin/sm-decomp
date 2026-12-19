use camera::RoomError;
use render::NoOwnerSet;
use serde::{Deserialize, Serialize};
use session::progress::Version;
use tilemap::{DoorRefusal, Refused, SlopeRefusal};
use types::{DoorwayId, bounded_quantity};

use crate::landing_load::LoadPhase;
use crate::named_start::NamedStart;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RoomId(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct StartPlace(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Entrance {
    Doorway(DoorwayId),
    Place(StartPlace),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoomLoadRequest {
    Into { room: RoomId, entrance: Entrance },
    Named(NamedStart),
}

bounded_quantity! {
    pub struct PopulationWorkStarts(Bounded<core::num::NonZeroU16, 1, 65535>) as u16;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomLoad {
    Passage {
        doorway: DoorwayId,
        work_starts: PopulationWorkStarts,
    },
    Start {
        request: RoomLoadRequest,
        preface: LoadPhase,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoomVersion {
    pub room: RoomId,
    pub version: Version,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoomLoadRefusal {
    UnsupportedStart,
    UnknownDoorway,
    UnknownRoom,
    DoorwayIntoOtherRoom,
    UnknownStartPlace,
    UnknownVersion,
    UnknownTileset,
    UnknownSpecies,
    UnknownColourOwner(NoOwnerSet),
    ScreensNotRoomSize,
    CameraRoom(RoomError),
    ScreensNotHeld,
    PlacementOutside(Refused),
    SlopeNotPlaced(SlopeRefusal),
    DoorCellRefused(DoorRefusal),
    ExitWithoutDoorCell,
    ExitToUnknownDoorway(DoorwayId),
    NoBeamColours,
    PartNotTaken,
    FamilyNotTaken,
    FamilyUnsupported,
}
