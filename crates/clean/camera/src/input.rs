use serde::{Deserialize, Serialize};
pub use types::motion::{Ascent, MotionOutputs, PlacementY, Travel, TurnsRound};
use types::{DoorwayId, Facing, Position, ScreenKind};

use crate::room::Room;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum LeadSetting {
    Ahead,
    KeepLeft,
    KeepRight,
    Near,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize)]
pub enum RoomBuild {
    Unchanged,
    Built,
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
    pub const fn after_passage(
        room_load: Option<DoorwayId>,
        boss_sets: Option<LeadSetting>,
    ) -> Self {
        Self {
            room_build: match room_load {
                Some(_) => RoomBuild::Built,
                None => RoomBuild::Unchanged,
            },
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

#[must_use]
pub fn motion_reading(outputs: MotionOutputs) -> Reading {
    let turns = outputs.turns;
    let turned = if [turns.skid, turns.moonwalk, turns.push].contains(&Travel::Backwards) {
        Travel::Backwards
    } else {
        Travel::WithFacing
    };
    Reading {
        travel: if turned == outputs.leap {
            Travel::WithFacing
        } else {
            Travel::Backwards
        },
        ascent: outputs.ascent,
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
            Self::Runs(outputs) => motion_reading(outputs),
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

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reading {
    pub travel: Travel,
    pub ascent: Ascent,
}

impl Default for Reading {
    fn default() -> Self {
        Self {
            travel: Travel::WithFacing,
            ascent: Ascent::NotRising,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Samus {
    pub position: Position,
    pub facing: Facing,
    pub motion: Motion,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum CameraTime {
    Running,
    Stopped,
}

#[derive(Clone, Copy, Debug)]
pub struct Frame<'a> {
    pub samus: Samus,
    pub room: &'a Room,
    pub screens: &'a [ScreenKind],
    pub lead: LeadChanges,
    pub time: CameraTime,
}
