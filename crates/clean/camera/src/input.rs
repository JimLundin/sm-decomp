use serde::{Deserialize, Serialize};
use types::{DoorwayId, Facing, Position};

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

    #[must_use]
    pub fn after_passage(room_load: Option<DoorwayId>, boss_sets: Option<LeadSetting>) -> Self {
        Self {
            room_build: room_load.is_some().into(),
            boss_sets,
        }
    }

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

types::stored_choice!(Travel, false => WithFacing, true => Backwards);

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

types::stored_choice!(Ascent, false => NotRising, true => Rising);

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

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(from = "bool", into = "bool")]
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

impl From<CameraTime> for bool {
    fn from(time: CameraTime) -> Self {
        time == CameraTime::Stopped
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Frame<'a> {
    pub samus: Samus,
    pub room: &'a Room,
    pub lead: LeadChanges,
    pub time: CameraTime,
}
