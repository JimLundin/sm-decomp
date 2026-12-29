use core::num::Wrapping;
use serde::{Deserialize, Serialize};
use types::ceres_shaft::ShaftView;
use types::{Facing, Pair, Px, Side, VerticalSpeed, ZERO};

use crate::shaft::overlay::StartShaftRotation;

const REACH_LEFT: Px = Wrapping(112);
const REACH_RIGHT: Px = Wrapping(144);
const REACH_TOP: Px = Wrapping(75);
const REACH_BOTTOM: Px = Wrapping(128);
const ELEVATOR_HOLD: u8 = 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TiltDirection {
    Forward,
    Backward,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShaftRotationMode {
    Still,
    Turning,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShaftRotation {
    pub mode: ShaftRotationMode,
    pub next: usize,
    pub direction: TiltDirection,
    pub hold: u16,
    pub view: ShaftView,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct TiltSample {
    pub hold: u16,
    pub diagonal: i16,
    pub cross: i16,
}

impl TiltSample {
    const fn matrix(self) -> [i16; 4] {
        [
            self.diagonal,
            self.cross,
            self.cross.wrapping_neg(),
            self.diagonal,
        ]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TiltTrack<'a>(&'a [TiltSample]);

impl<'a> TiltTrack<'a> {
    const MIN_SAMPLES: usize = 2;

    #[must_use]
    pub const fn from_array<const N: usize>(samples: &'a [TiltSample; N]) -> Self {
        const {
            assert!(
                N >= Self::MIN_SAMPLES,
                "a tilt track needs at least two samples"
            );
        };
        Self(samples)
    }

    #[must_use]
    pub const fn new(samples: &'a [TiltSample]) -> Option<Self> {
        if samples.len() < Self::MIN_SAMPLES {
            None
        } else {
            Some(Self(samples))
        }
    }

    fn step(self, index: usize, previous_direction: TiltDirection) -> Option<TiltStep> {
        let sample = self.0.get(index)?;
        let last = self.0.len().saturating_sub(1);
        let direction = inward_at_end(index, last, previous_direction);
        let next = match direction {
            TiltDirection::Forward => index.saturating_add(1),
            TiltDirection::Backward => index.saturating_sub(1),
        };
        Some(TiltStep {
            matrix: sample.matrix(),
            hold: sample.hold,
            next,
            direction: inward_at_end(next, last, direction),
        })
    }
}

struct TiltStep {
    matrix: [i16; 4],
    hold: u16,
    next: usize,
    direction: TiltDirection,
}

const fn inward_at_end(index: usize, last: usize, direction: TiltDirection) -> TiltDirection {
    match index {
        0 => TiltDirection::Forward,
        turn if turn == last => TiltDirection::Backward,
        _ => direction,
    }
}

impl ShaftRotation {
    fn turn(&mut self, start: Option<StartShaftRotation>, track: TiltTrack) -> ShaftView {
        if start.is_some() {
            self.mode = ShaftRotationMode::Turning;
        }
        let sample_step = match (self.mode, self.hold) {
            (ShaftRotationMode::Still, _) => None,
            (ShaftRotationMode::Turning, 0) => track.step(self.next, self.direction),
            (ShaftRotationMode::Turning, hold) => {
                self.hold = hold.saturating_sub(1);
                None
            }
        };
        if let Some(TiltStep {
            matrix,
            hold,
            next,
            direction,
        }) = sample_step
        {
            self.view = ShaftView {
                pivot: self.view.pivot,
                matrix,
            };
            self.hold = hold;
            self.next = next;
            self.direction = direction;
        }
        self.view
    }
}

pub fn turn_shaft_rotation(
    rotation: &mut ShaftRotation,
    start: Option<StartShaftRotation>,
    track: TiltTrack<'_>,
) -> ShaftView {
    rotation.turn(start, track)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EarlierShaftPose {
    Standing(Side),
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShaftPlacement {
    pub centre: Pair<Px>,
    pub vertical_speed: VerticalSpeed,
    pub facing: Facing,
    pub earlier_pose: EarlierShaftPose,
}

impl ShaftPlacement {
    fn is_at_elevator(self) -> bool {
        let Pair { x, y } = self.centre;
        x > REACH_LEFT
            && x <= REACH_RIGHT
            && (REACH_TOP..REACH_BOTTOM).contains(&y)
            && self.vertical_speed == VerticalSpeed(ZERO)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ElevatorAnimation {
    Preserve,
    StartStanding,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ElevatorLock {
    pub standing: Side,
    pub animation: ElevatorAnimation,
    pub hold: u8,
    pub scene_fade: [u8; 2],
}

#[must_use]
pub fn elevator_reached(
    mode: ShaftRotationMode,
    ordinary_play: Option<ShaftPlacement>,
) -> Option<ElevatorLock> {
    let her =
        ordinary_play.filter(|her| mode == ShaftRotationMode::Turning && her.is_at_elevator())?;
    let standing = Side::of(her.facing);
    let animation = if her.earlier_pose == EarlierShaftPose::Standing(standing) {
        ElevatorAnimation::Preserve
    } else {
        ElevatorAnimation::StartStanding
    };
    Some(ElevatorLock {
        standing,
        animation,
        hold: ELEVATOR_HOLD,
        scene_fade: [0, 0],
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShaftTurn {
    pub view: ShaftView,
    pub elevator: Option<ElevatorLock>,
}

pub fn turn_shaft(
    rotation: &mut ShaftRotation,
    start: Option<StartShaftRotation>,
    track: TiltTrack<'_>,
    ordinary_play: Option<ShaftPlacement>,
) -> ShaftTurn {
    let view = turn_shaft_rotation(rotation, start, track);
    ShaftTurn {
        view,
        elevator: elevator_reached(rotation.mode, ordinary_play),
    }
}
