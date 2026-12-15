use super::rows::{FORWARD, seen};
use crate::pose::{Action, Aim, Gun, Legs, Pose};
use types::{Body, Buttons, Facing, Hit, PushFrames, Side};

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Push {
    Up,
    Down,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub struct Knockback {
    pub time_left: PushFrames,
    pub side: Side,
    pub push: Option<Push>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Recoil {
    Recoils,
    KeepsHerPose,
    Waits,
}

impl Knockback {
    #[must_use]
    pub const fn spent(side: Side) -> Self {
        Self {
            time_left: PushFrames::NONE,
            side,
            push: None,
        }
    }

    pub(crate) const fn take(&mut self, hit: Option<Hit>) {
        if let Some(hit) = hit {
            self.time_left = hit.push;
            self.side = hit.side;
        }
    }

    pub(crate) fn due(self) -> bool {
        self.push.is_none() && self.time_left != PushFrames::NONE
    }

    pub(crate) fn ends(self) -> bool {
        self.push.is_some() && self.time_left == PushFrames::NONE
    }

    pub(crate) const fn count_down(&mut self) {
        self.time_left = self.time_left.less_one();
    }
}

impl Recoil {
    #[must_use]
    pub const fn of(pose: Pose) -> Self {
        match pose.action {
            Action::Turning(_)
            | Action::Crouching
            | Action::Morphing
            | Action::StandingUp
            | Action::Unmorphing
            | Action::Recoiling
            | Action::Leaping => Self::Waits,
            Action::AgainstWall
            | Action::Falling
            | Action::Jumping
            | Action::Landing(_)
            | Action::Moonwalking
            | Action::Rolling
            | Action::Running
            | Action::Spinning
            | Action::Still
            | Action::TakingOff
            | Action::WallJumping => match pose.body {
                Body::Upright | Body::Crouched => Self::Recoils,
                Body::Ball | Body::SpringBall => Self::KeepsHerPose,
            },
        }
    }

    #[must_use]
    pub fn push(self, pad: Buttons, facing: Facing) -> Push {
        if self == Self::Recoils && seen(pad, facing).any(FORWARD) {
            Push::Down
        } else {
            Push::Up
        }
    }
}

#[must_use]
pub const fn recoiling(facing: Facing) -> Pose {
    Pose {
        body: Body::Upright,
        action: Action::Recoiling,
        facing,
        aim: Aim::Forward,
        gun: Gun::Stowed,
        legs: Legs::Together,
    }
}
