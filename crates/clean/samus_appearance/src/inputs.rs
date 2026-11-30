use enum_map::{Enum, EnumMap};
use serde::{Deserialize, Serialize};
use types::{Fixed, Item, Pose, RowColours, Set, Sprite, WholeEnergy};

use crate::clip::{Clip, Paces, Slowdown};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Figure {
    pub pose: Pose,
    pub sprite: Sprite,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, Serialize, Deserialize)]
pub enum Suit {
    Power,
    Varia,
    Gravity,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GrappleActivity {
    Dormant,
    Busy,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PulseColours {
    pub hurt: RowColours,
    pub suits: EnumMap<Suit, RowColours>,
    pub cinematic_grey: RowColours,
}

pub trait AppearanceContent {
    fn clip(&self, figure: &Figure) -> Option<&Clip>;
    fn paces(&self) -> &Paces;
    fn pulse_colours(&self) -> &PulseColours;
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct MissingClip(pub Figure);

pub fn clip_of(content: &impl AppearanceContent, figure: Figure) -> Result<&Clip, MissingClip> {
    content.clip(&figure).ok_or(MissingClip(figure))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Enum, Serialize, Deserialize)]
pub enum MoveEvent {
    StandingRestart,
    WallJumpReadied,
    HandedOver,
    ForcedRecoil,
    PushStarted,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Dash {
    Off,
    On,
    Began,
    Lost,
    BeganAndLost,
    Stopped,
}

impl Dash {
    #[must_use]
    pub const fn dashing_as_the_clip_moves_on(self) -> bool {
        match self {
            Self::On | Self::Began | Self::Lost | Self::BeganAndLost => true,
            Self::Off | Self::Stopped => false,
        }
    }

    #[must_use]
    pub const fn began(self) -> bool {
        match self {
            Self::Began | Self::BeganAndLost => true,
            Self::Off | Self::On | Self::Lost | Self::Stopped => false,
        }
    }

    #[must_use]
    pub const fn lost(self) -> bool {
        match self {
            Self::Lost | Self::BeganAndLost | Self::Stopped => true,
            Self::Off | Self::On | Self::Began => false,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct DashReport {
    pub dashing_after_moves: bool,
    pub began: bool,
    pub lost: bool,
}

impl DashReport {
    #[must_use]
    pub const fn dash(self) -> Dash {
        match (self.dashing_after_moves, self.began, self.lost) {
            (false, _, true) => Dash::Stopped,
            (false, _, false) => Dash::Off,
            (true, true, true) => Dash::BeganAndLost,
            (true, true, false) => Dash::Began,
            (true, false, true) => Dash::Lost,
            (true, false, false) => Dash::On,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Liquid {
    pub step_slowdown: Slowdown,
    pub start_slowdown: Slowdown,
    pub submerged: bool,
}

impl Liquid {
    pub const NONE: Self = Self {
        step_slowdown: Slowdown::NONE,
        start_slowdown: Slowdown::NONE,
        submerged: false,
    };
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Enum, Serialize, Deserialize)]
pub enum Activity {
    Cinematic,
    Boss,
    SpecialColourTime,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u16")]
pub struct Charge(u16);

impl TryFrom<u16> for Charge {
    type Error = &'static str;
    fn try_from(value: u16) -> Result<Self, Self::Error> {
        Self::new(value).ok_or("charge must be from 0 to 32767 frames")
    }
}

impl Charge {
    pub const MOST: u16 = 32767;
    pub const QUIET_BELOW: u16 = 16;

    #[must_use]
    pub const fn new(frames: u16) -> Option<Self> {
        if frames <= Self::MOST {
            Some(Self(frames))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn frames(self) -> u16 {
        self.0
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Inputs {
    pub figure: Figure,
    pub figure_after: Figure,
    pub moves: Set<MoveEvent>,
    pub dash: Dash,
    pub run_held: bool,
    pub heading_down: bool,
    pub vertical_speed: Fixed,
    pub energy: WholeEnergy,
    pub items: Set<Item>,
    pub liquid: Liquid,
    pub sounds_waiting: SoundsWaiting,
    pub activities: Set<Activity>,
    pub shoot_held: bool,
    pub charge: Charge,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(try_from = "u8")]
pub struct SoundsWaiting(u8);

impl TryFrom<u8> for SoundsWaiting {
    type Error = &'static str;
    fn try_from(value: u8) -> Result<Self, Self::Error> {
        Self::new(value).ok_or("sounds waiting must be from 0 to 15")
    }
}

impl SoundsWaiting {
    pub const MOST: u8 = 15;

    #[must_use]
    pub const fn new(waiting: u8) -> Option<Self> {
        if waiting <= Self::MOST {
            Some(Self(waiting))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn count(self) -> u8 {
        self.0
    }
}
