use enum_map::Enum;
use types::room_cell::StandInWay;
use types::serde::{Deserialize, Serialize};
use types::{Cell, InsidePoint, InsideTouch, ReachedTouch, Screen, ScreenKind, Way};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum)]
pub enum HitBy {
    Beam,
    Bomb,
    Grapple,
    Missile,
    PowerBomb,
    SuperMissile,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, Deserialize)]
#[serde(crate = "types::serde")]
pub enum Motion {
    Dashing,
    Shinesparking,
    ScrewAttacking,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    Meets { cell: Cell, meeting: Meeting },
    OtherPart,
}

impl From<InsideTouch> for Request {
    fn from(inside: InsideTouch) -> Self {
        Self::Meets {
            cell: inside.room_cell,
            meeting: Meeting::Inside(inside.point),
        }
    }
}

impl From<ReachedTouch> for Request {
    fn from(reached: ReachedTouch) -> Self {
        Self::Meets {
            cell: reached.room_cell,
            meeting: Meeting::Touch(reached.touch.way),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Meeting {
    Inside(InsidePoint),
    Touch(Way),
    Hit(HitBy),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(crate = "types::serde")]
pub enum Run {
    Runs,
    Paused,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde")]
pub enum Placement {
    Scroll {
        cell: Cell,
        changes: Vec<ScreenChange>,
    },
    StandIn {
        cell: Cell,
        way: StandInWay,
        reach: i8,
    },
    OtherPart,
}

impl Placement {
    #[must_use]
    pub const fn cell(&self) -> Option<Cell> {
        match self {
            Self::Scroll { cell, .. } | Self::StandIn { cell, .. } => Some(*cell),
            Self::OtherPart => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde")]
pub struct ScreenChange {
    pub screen: Screen,
    pub becomes: ScreenKind,
}
