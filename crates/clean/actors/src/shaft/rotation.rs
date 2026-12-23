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

    const fn advance(self, rotation: &mut ShaftRotation) {
        let last = self.0.len().saturating_sub(1);
        let direction = inward_at_end(rotation.next, last, rotation.direction);
        let next = match direction {
            TiltDirection::Forward => rotation.next.saturating_add(1),
            TiltDirection::Backward => rotation.next.saturating_sub(1),
        };
        rotation.next = next;
        rotation.direction = inward_at_end(next, last, direction);
    }
}

const fn inward_at_end(index: usize, last: usize, direction: TiltDirection) -> TiltDirection {
    if index == 0 {
        TiltDirection::Forward
    } else if index == last {
        TiltDirection::Backward
    } else {
        direction
    }
}

pub fn turn_shaft_rotation(
    rotation: &mut ShaftRotation,
    start: Option<StartShaftRotation>,
    track: TiltTrack<'_>,
) -> ShaftView {
    if start.is_some() {
        rotation.mode = ShaftRotationMode::Turning;
    }
    if rotation.mode == ShaftRotationMode::Turning {
        if rotation.hold > 0 {
            rotation.hold = rotation.hold.saturating_sub(1);
        } else if let Some(sample) = track.0.get(rotation.next) {
            rotation.view.matrix = sample.matrix();
            rotation.hold = sample.hold;
            track.advance(rotation);
        }
    }
    rotation.view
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
            && self.vertical_speed.0 == ZERO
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
