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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct LeadChanges {
    pub room_built: bool,
    pub boss_sets: Option<LeadSetting>,
}

impl LeadChanges {
    pub const NONE: Self = Self {
        room_built: false,
        boss_sets: None,
    };

    pub(crate) fn applied(self, lead: LeadSetting) -> LeadSetting {
        let built = if self.room_built {
            LeadSetting::Ahead
        } else {
            lead
        };
        self.boss_sets.unwrap_or(built)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct TurnsRound {
    pub skid: bool,
    pub moonwalk: bool,
    pub push: bool,
}

impl TurnsRound {
    const fn any(self) -> bool {
        self.skid || self.moonwalk || self.push
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlacementY(pub u16);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct MotionOutputs {
    pub placed: Option<PlacementY>,
    pub turns: TurnsRound,
    pub leap: bool,
    pub rising: bool,
}

impl MotionOutputs {
    const fn reading(self) -> Reading {
        Reading {
            backwards: self.turns.any() != self.leap,
            rising: self.rising,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Motion {
    Runs(MotionOutputs),
    Held,
}

impl Motion {
    pub(crate) const fn reading(self, last: Reading) -> Reading {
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
    pub backwards: bool,
    pub rising: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Samus {
    pub position: Position,
    pub facing: Facing,
    pub motion: Motion,
}

#[derive(Clone, Copy, Debug)]
pub struct Frame<'a> {
    pub samus: Samus,
    pub room: &'a Room,
    pub lead: LeadChanges,
    pub time_stopped: bool,
}
