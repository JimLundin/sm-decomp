use serde::{Deserialize, Serialize};
use types::Side;

use crate::ceres::puff::VentFacing;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CeresEntry {
    Door(DoorEntry),
    Vent(VentMount),
    Ridley,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DoorEntry {
    Door(Side),
    RidleyDoor,
    ShaftDoor,
    GetawayWall(Side),
    Overlay,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum VentMount {
    Facing(VentFacing),
    ShaftLeft,
    ShaftRight,
}
