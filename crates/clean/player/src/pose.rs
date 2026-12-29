use types::Facing;

#[cfg(test)]
pub mod tests;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, serde::Serialize, serde::Deserialize)]
pub enum Body {
    Upright,
    Crouched,
    Ball,
    SpringBall,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, serde::Serialize, serde::Deserialize)]
pub enum Action {
    AgainstWall,
    Crouching,
    Falling,
    Jumping,
    Landing(LandedFrom),
    Leaping,
    Moonwalking,
    Morphing,
    Recoiling,
    Rolling,
    Running,
    Spinning,
    StandingUp,
    Still,
    TakingOff,
    Turning(Turn),
    Unmorphing,
    WallJumping,
}

impl Action {
    #[must_use]
    pub const fn is_spin(self) -> bool {
        matches!(self, Self::Spinning | Self::WallJumping)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, serde::Serialize, serde::Deserialize)]
pub enum LandedFrom {
    Jump,
    Spin,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, serde::Serialize, serde::Deserialize)]
pub enum Turn {
    Fall,
    Ground,
    Jump,
    MoonwalkJump,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, serde::Serialize, serde::Deserialize)]
pub enum Aim {
    Forward,
    Up,
    UpForward,
    DownForward,
    Down,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, serde::Serialize, serde::Deserialize)]
pub enum Gun {
    Drawn,
    Stowed,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, serde::Serialize, serde::Deserialize)]
pub enum Legs {
    Striding,
    Together,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, serde::Serialize, serde::Deserialize)]
pub struct Pose {
    pub body: Body,
    pub action: Action,
    pub facing: Facing,
    pub aim: Aim,
    pub gun: Gun,
    pub legs: Legs,
}

impl Pose {
    #[must_use]
    pub const fn is_upright_still(self) -> bool {
        matches!((self.body, self.action), (Body::Upright, Action::Still))
    }

    pub(crate) const fn is_standing_unaimed(self) -> bool {
        self.is_upright_still() && matches!(self.aim, Aim::Forward)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part<T: 'static> {
    Any,
    OneOf(&'static [T]),
    AnyBut(&'static [T]),
}

impl<T: Copy + PartialEq> Part<T> {
    #[must_use]
    pub fn is_allowed(self, member: T) -> bool {
        match self {
            Self::Any => true,
            Self::OneOf(members) => members.contains(&member),
            Self::AnyBut(members) => !members.contains(&member),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PoseSet {
    pub body: Part<Body>,
    pub action: Part<Action>,
    pub aim: Part<Aim>,
    pub facing: Part<Facing>,
    pub gun: Part<Gun>,
    pub legs: Part<Legs>,
}

impl PoseSet {
    pub const ANY: Self = Self {
        body: Part::Any,
        action: Part::Any,
        aim: Part::Any,
        facing: Part::Any,
        gun: Part::Any,
        legs: Part::Any,
    };

    #[must_use]
    pub const fn doing(body: Part<Body>, actions: &'static [Action]) -> Self {
        Self {
            body,
            action: Part::OneOf(actions),
            ..Self::ANY
        }
    }

    #[must_use]
    pub fn has_pose(&self, pose: Pose) -> bool {
        self.body.is_allowed(pose.body)
            && self.action.is_allowed(pose.action)
            && self.aim.is_allowed(pose.aim)
            && self.facing.is_allowed(pose.facing)
            && self.gun.is_allowed(pose.gun)
            && self.legs.is_allowed(pose.legs)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, serde::Serialize, serde::Deserialize)]
pub enum Sprite {
    Plain,
    ScrewAttack,
    SpaceJump,
    OtherSuit,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum ClipEnd {
    End,
    EndUnlessJump,
}
