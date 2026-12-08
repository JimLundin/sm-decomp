use core::num::NonZeroUsize;

use camera::RoomError;
use enum_map::Enum;
use serde::{Deserialize, Serialize};
use tilemap::{DoorRefusal, Refused, SlopeRefusal};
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, Serialize, Deserialize)]
pub enum NamedStart {
    LandingSite,
    StationStart,
    Elsewhere,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoomLoadRequest {
    Into { room: RoomId, entrance: Entrance },
    Named(NamedStart),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum RoomLoadProgress {
    Setup,
    Gone(NonZeroUsize),
    Graphics,
    Placed(NonZeroUsize),
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoomLoadRefusal {
    UnsupportedStart,
    UnknownDoorway,
    OtherDoorway,
    UnknownRoom,
    DoorwayIntoOtherRoom,
    UnknownStartPlace,
    UnknownVersion,
    UnknownTileset,
    UnknownSpecies,
    ScreensNotRoomSize,
    CameraRoom(RoomError),
    ScreensNotHeld,
    PlacementOutside(Refused),
    SlopeNotPlaced(SlopeRefusal),
    DoorCellRefused(DoorRefusal),
    ExitWithoutDoorCell,
    ExitToUnknownDoorway(DoorwayId),
    NoBeamRow,
    PartNotTaken,
    FamilyNotTaken,
    FamilyUnsupported,
}
