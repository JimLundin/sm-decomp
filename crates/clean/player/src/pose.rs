use types::{Body, Facing, LandedFrom, Turn};

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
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
    pub const fn spins(self) -> bool {
        matches!(self, Self::Spinning | Self::WallJumping)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Aim {
    Forward,
    Up,
    UpForward,
    DownForward,
    Down,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Gun {
    Drawn,
    Stowed,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Legs {
    Striding,
    Together,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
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
    pub const fn stands_upright(self) -> bool {
        matches!((self.body, self.action), (Body::Upright, Action::Still))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum FiringDirection {
    Left,
    Right,
    DownLeft,
    DownRight,
    UpLeft,
    UpRight,
    DownFacingLeft,
    DownFacingRight,
    UpFacingLeft,
    UpFacingRight,
}
