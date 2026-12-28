use crate::equipment::Equipment;
use crate::pose::{Pose, Sprite};
use enum_map::{Enum, EnumMap};
use render::RowColours;
use serde::{Deserialize, Serialize};
use types::suit::Suit;
use types::{Fixed, Set, WholeEnergy, bounded_quantity};

use crate::appearance::clip::{Clip, ClipSlowdown, Paces};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Serialize, Deserialize)]
pub struct Figure {
    pub pose: Pose,
    pub sprite: Sprite,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GrappleActivity {
    Dormant,
    Busy,
}

#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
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

pub(crate) fn clip_of(
    content: &impl AppearanceContent,
    figure: Figure,
) -> Result<&Clip, MissingClip> {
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
        matches!(self.report().dashing_after_moves, DashDuringMoves::On)
    }

    #[must_use]
    pub const fn began(self) -> bool {
        matches!(self.report().began, DashStart::Began)
    }

    #[must_use]
    pub const fn lost(self) -> bool {
        matches!(self.report().lost, DashEnd::Lost)
    }

    const fn report(self) -> DashReport {
        match self {
            Self::Off => DashReport {
                dashing_after_moves: DashDuringMoves::Off,
                began: DashStart::Kept,
                lost: DashEnd::Kept,
            },
            Self::On => DashReport {
                dashing_after_moves: DashDuringMoves::On,
                began: DashStart::Kept,
                lost: DashEnd::Kept,
            },
            Self::Began => DashReport {
                dashing_after_moves: DashDuringMoves::On,
                began: DashStart::Began,
                lost: DashEnd::Kept,
            },
            Self::Lost => DashReport {
                dashing_after_moves: DashDuringMoves::On,
                began: DashStart::Kept,
                lost: DashEnd::Lost,
            },
            Self::BeganAndLost => DashReport {
                dashing_after_moves: DashDuringMoves::On,
                began: DashStart::Began,
                lost: DashEnd::Lost,
            },
            Self::Stopped => DashReport {
                dashing_after_moves: DashDuringMoves::Off,
                began: DashStart::Kept,
                lost: DashEnd::Lost,
            },
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum DashDuringMoves {
    Off,
    On,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum DashStart {
    Kept,
    Began,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum DashEnd {
    Kept,
    Lost,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct DashReport {
    pub dashing_after_moves: DashDuringMoves,
    pub began: DashStart,
    pub lost: DashEnd,
}

impl DashReport {
    #[must_use]
    pub const fn dash(self) -> Dash {
        match (self.dashing_after_moves, self.began, self.lost) {
            (DashDuringMoves::Off, _, DashEnd::Lost) => Dash::Stopped,
            (DashDuringMoves::Off, _, DashEnd::Kept) => Dash::Off,
            (DashDuringMoves::On, DashStart::Began, DashEnd::Lost) => Dash::BeganAndLost,
            (DashDuringMoves::On, DashStart::Began, DashEnd::Kept) => Dash::Began,
            (DashDuringMoves::On, DashStart::Kept, DashEnd::Lost) => Dash::Lost,
            (DashDuringMoves::On, DashStart::Kept, DashEnd::Kept) => Dash::On,
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Submersion {
    #[default]
    AboveLiquid,
    Submerged,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum ButtonHold {
    #[default]
    Released,
    Held,
}

impl ButtonHold {
    #[must_use]
    pub const fn of(held: types::Buttons, binding: types::Buttons) -> Self {
        if held.has_any(binding) {
            Self::Held
        } else {
            Self::Released
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum DrawVerticalHeading {
    #[default]
    UpOrStill,
    Down,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Liquid {
    pub step_slowdown: ClipSlowdown,
    pub start_slowdown: ClipSlowdown,
    pub submerged: Submersion,
}

impl Liquid {
    pub const NONE: Self = Self {
        step_slowdown: ClipSlowdown::NONE,
        start_slowdown: ClipSlowdown::NONE,
        submerged: Submersion::AboveLiquid,
    };
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Enum, Serialize, Deserialize)]
pub enum Activity {
    Cinematic,
    Boss,
    SpecialColourTime,
}

const MOST_CHARGE: u16 = 32767;

bounded_quantity! {
    pub struct Charge(Bounded<u16, 0, MOST_CHARGE>) as u16;
}

impl Charge {
    pub const MOST: u16 = MOST_CHARGE;
    pub const QUIET_BELOW: u16 = 16;

    #[must_use]
    pub const fn frames(self) -> u16 {
        self.get()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Inputs {
    pub figure: Figure,
    pub figure_after: Figure,
    pub moves: Set<MoveEvent>,
    pub dash: Dash,
    pub run_held: ButtonHold,
    pub heading_down: DrawVerticalHeading,
    pub vertical_speed: Fixed,
    pub energy: WholeEnergy,
    pub items: Equipment,
    pub liquid: Liquid,
    pub activities: Set<Activity>,
    pub shoot_held: ButtonHold,
    pub charge: Charge,
}
