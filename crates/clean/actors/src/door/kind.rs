use core::num::Wrapping;

use enum_map::Enum;
use serde::{Deserialize, Serialize};
use types::{Pair, Radius};

const REFERENCE_DOOR_HALF_WIDTH: u16 = 8;
const REFERENCE_DOOR_HALF_HEIGHT: u16 = 32;

pub const REFERENCE_DOOR_RADIUS: Radius = Pair {
    x: Wrapping(REFERENCE_DOOR_HALF_WIDTH),
    y: Wrapping(REFERENCE_DOOR_HALF_HEIGHT),
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
pub enum DoorKind {
    Door,
    GetawayWall,
    RidleyDoor,
    ShaftDoor,
}
