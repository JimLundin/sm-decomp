use serde::{Deserialize, Serialize};
use types::{Facing, Position};

use crate::room::Room;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum LeadSetting {
    #[default]
    Ahead,
    KeepLeft,
    KeepRight,
    Near,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Deserialize)]
#[serde(from = "bool")]
pub enum RoomBuild {
    #[default]
    Unchanged,
    Built,
}

impl From<bool> for RoomBuild {
    fn from(built: bool) -> Self {
        if built { Self::Built } else { Self::Unchanged }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct LeadChanges {
    pub room_build: RoomBuild,
    pub boss_sets: Option<LeadSetting>,
}

impl LeadChanges {
    pub const NONE: Self = Self {
        room_build: RoomBuild::Unchanged,
        boss_sets: None,
    };

    pub(crate) fn applied(self, lead: LeadSetting) -> LeadSetting {
        let built = if self.room_build == RoomBuild::Built {
            LeadSetting::Ahead
        } else {
            lead
        };
        self.boss_sets.unwrap_or(built)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(from = "bool", into = "bool")]
pub enum Travel {
    #[default]
    WithFacing,
    Backwards,
}

impl From<bool> for Travel {
    fn from(backwards: bool) -> Self {
        if backwards {
            Self::Backwards
        } else {
            Self::WithFacing
        }
    }
}

impl From<Travel> for bool {
    fn from(travel: Travel) -> Self {
        travel == Travel::Backwards
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct TurnsRound {
    pub skid: Travel,
    pub moonwalk: Travel,
    pub push: Travel,
}

impl TurnsRound {
    fn any(self) -> bool {
        [self.skid, self.moonwalk, self.push].contains(&Travel::Backwards)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlacementY(pub u16);

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(from = "bool", into = "bool")]
pub enum Ascent {
    #[default]
    NotRising,
    Rising,
}

impl From<bool> for Ascent {
    fn from(rising: bool) -> Self {
        if rising {
            Self::Rising
        } else {
            Self::NotRising
        }
    }
}

impl From<Ascent> for bool {
    fn from(ascent: Ascent) -> Self {
        ascent == Ascent::Rising
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct MotionOutputs {
    pub placed: Option<PlacementY>,
    pub turns: TurnsRound,
    pub leap: Travel,
    pub ascent: Ascent,
}

impl MotionOutputs {
    #[must_use]
    pub fn reading(self) -> Reading {
        Reading {
            travel: Travel::from(self.turns.any() != (self.leap == Travel::Backwards)),
            ascent: self.ascent,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Motion {
    Runs(MotionOutputs),
    Held,
}

impl Motion {
    pub(crate) fn reading(self, last: Reading) -> Reading {
        match self {
            Self::Runs(outputs) => outputs.reading(),
            Self::Held => last,
        }
    }

    pub(crate) const fn placed(self) -> Option<PlacementY> {
        match self {
            Self::Runs(outputs) => outputs.placed,
            Self::Held => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct Reading {
    #[serde(rename = "backwards")]
    pub travel: Travel,
    #[serde(rename = "rising")]
    pub ascent: Ascent,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Samus {
    pub position: Position,
    pub facing: Facing,
    pub motion: Motion,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Deserialize)]
#[serde(from = "bool")]
pub enum CameraTime {
    #[default]
    Running,
    Stopped,
}

impl From<bool> for CameraTime {
    fn from(stopped: bool) -> Self {
        if stopped {
            Self::Stopped
        } else {
            Self::Running
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Frame<'a> {
    pub samus: Samus,
    pub room: &'a Room,
    pub lead: LeadChanges,
    pub time: CameraTime,
}
