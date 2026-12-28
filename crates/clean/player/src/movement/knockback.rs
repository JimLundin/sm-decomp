use crate::pose::{Action, Aim, Body, Gun, Legs, Pose};
use types::{Facing, Hit, PushFrames, Side};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PushStart {
    #[default]
    NoPush,
    Started,
}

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
pub(crate) enum Recoil {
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
        if let Some(impact) = hit {
            self.time_left = impact.push;
            self.side = impact.side;
        }
    }

    pub(crate) fn can_start(self) -> bool {
        self.push.is_none() && self.time_left != PushFrames::NONE
    }

    pub(crate) fn is_push_expired(self) -> bool {
        self.push.is_some() && self.time_left == PushFrames::NONE
    }

    pub(crate) const fn start_push(&mut self, push: Push) {
        self.push = Some(push);
    }

    pub(crate) const fn end_push(&mut self) {
        self.push = None;
    }

    pub(crate) const fn count_down(&mut self) {
        self.time_left = self.time_left.less_one();
    }
}

impl Recoil {
    #[must_use]
    pub(crate) const fn of(pose: Pose) -> Self {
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
}

#[must_use]
pub(crate) const fn recoiling(facing: Facing) -> Pose {
    Pose {
        body: Body::Upright,
        action: Action::Recoiling,
        facing,
        aim: Aim::Forward,
        gun: Gun::Stowed,
        legs: Legs::Together,
    }
}
