use core::num::Wrapping;

use enum_map::Enum;
use serde::{Deserialize, Serialize};
use types::{Pair, Radius, Side};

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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
pub enum DoorVariant {
    DoorLeft,
    DoorRight,
    ShaftDoor,
    RidleyDoor,
    WallLeft,
    WallRight,
}

impl DoorVariant {
    #[must_use]
    pub const fn kind(self) -> DoorKind {
        match self {
            Self::DoorLeft | Self::DoorRight => DoorKind::Door,
            Self::ShaftDoor => DoorKind::ShaftDoor,
            Self::RidleyDoor => DoorKind::RidleyDoor,
            Self::WallLeft | Self::WallRight => DoorKind::GetawayWall,
        }
    }

    #[must_use]
    pub const fn facing(self) -> Side {
        match self {
            Self::DoorLeft | Self::ShaftDoor | Self::WallLeft => Side::Left,
            Self::DoorRight | Self::RidleyDoor | Self::WallRight => Side::Right,
        }
    }

    #[must_use]
    pub const fn ordinary(facing: Side) -> Self {
        match facing {
            Side::Left => Self::DoorLeft,
            Side::Right => Self::DoorRight,
        }
    }

    #[must_use]
    pub const fn wall(facing: Side) -> Self {
        match facing {
            Side::Left => Self::WallLeft,
            Side::Right => Self::WallRight,
        }
    }

    pub(super) fn admits_show(self, variant: Self) -> bool {
        self == variant
            || matches!(
                (self, variant),
                (Self::ShaftDoor, Self::DoorLeft) | (Self::RidleyDoor, Self::DoorRight)
            )
    }
}
