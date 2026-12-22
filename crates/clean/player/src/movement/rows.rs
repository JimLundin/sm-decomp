use crate::movement::knockback::Push;
use crate::movement::rules::{Gait, Lowers};
use crate::pose::{Action, Aim, Body, Gun, Legs, Part, Pose, PoseSet, Turn};
use types::button::{self, AIM_DOWN, AIM_UP, DOWN, JUMP, LEFT, RIGHT, RUN, SHOOT, UP};
use types::{Buttons, Facing, Item, Side};

pub(crate) const FORWARD: Buttons = Buttons(0x200);
pub(crate) const BACK: Buttons = Buttons(0x400);
pub(crate) const SIDES: Buttons = Buttons(LEFT.0 | RIGHT.0);
pub(crate) const PAD: Buttons =
    Buttons(RUN.0 | JUMP.0 | SHOOT.0 | LEFT.0 | RIGHT.0 | UP.0 | DOWN.0 | AIM_UP.0 | AIM_DOWN.0);

#[must_use]
pub(crate) const fn seen(pad: Buttons, facing: Facing) -> Buttons {
    let (ahead, behind) = if matches!(facing, Facing::Left) {
        (LEFT, RIGHT)
    } else {
        (RIGHT, LEFT)
    };
    let mut seen = pad.0 & PAD.0;
    if pad.any(ahead) {
        seen |= FORWARD.0;
    }
    if pad.any(behind) {
        seen |= BACK.0;
    }
    Buttons(seen)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Doing {
    Standing,
    Running,
    TakingOff,
    StraightJump,
    Spinning,
    Falling,
    WallJumping,
    Moonwalking,
    AgainstWall,
    Crouched,
    Ball,
    Hop,
    Turning,
    Shaping,
    Recoiling,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Drift {
    Ground,
    Air,
    BallAir,
    Spin,
    WallJump,
}

#[derive(Clone, Copy)]
pub(crate) struct BuildSpeed {
    pub gait: Gait,
    pub drift: Drift,
}

#[derive(Clone, Copy)]
pub(crate) enum Moves {
    Build(BuildSpeed),
    HaltsAfterDash,
    Rest,
    TakeOff,
    DashKeepingSpeeds,
    Pushed(Push),
    DropsInPlace,
    Leap,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Footing {
    OnHerFeet,
    ChangingShape,
    Turning,
    Ball,
}

pub(crate) struct Situation {
    pub doing: Doing,
    pub moves: Moves,
    pub footing: Footing,
    pub rows: &'static [Row],
    pub last: Row,
}

pub(crate) struct Class {
    pub poses: PoseSet,
    pub is: &'static Situation,
}

#[derive(Clone, Copy)]
pub(crate) enum Test {
    Held(Buttons),
    Pressed(Buttons),
    Not(&'static Self),
    Aimed(&'static [Aim]),
    Gun(Gun),
    Faces(Side),
    Body(&'static [Body]),
    Action(&'static [Action]),
    Doing(&'static [Doing]),
    Airborne,
    With(&'static [Item]),
    Moving,
    Met(Met),
}

pub(crate) struct Aiming {
    pub when: &'static [Test],
    pub aim: Aim,
}

#[derive(Clone, Copy)]
pub(crate) enum NextFacing {
    Kept,
    Back,
    To(Facing),
}

#[derive(Clone, Copy)]
pub(crate) struct Next {
    pub body: Option<Body>,
    pub action: Option<Action>,
    pub facing: NextFacing,
    pub aim: &'static [Aiming],
    pub gun: Option<Gun>,
    pub legs: Option<Legs>,
    pub lower: Option<Lowers>,
}

impl Next {
    #[must_use]
    pub(crate) fn pose_from(self, p: Pose, aim: Option<Aim>) -> Pose {
        let facing = match self.facing {
            NextFacing::Kept => p.facing,
            NextFacing::Back => p.facing.back(),
            NextFacing::To(side) => side,
        };
        Pose {
            body: self.body.unwrap_or(p.body),
            action: self.action.unwrap_or(p.action),
            facing,
            aim: aim.unwrap_or(p.aim),
            gun: self.gun.unwrap_or(p.gun),
            legs: self.legs.unwrap_or(p.legs),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Effect {
    Rise,
    LiftIfUnaimed,
    TurnRound,
    TurnRoundIfFacingChanges,
    EndSkid,
    AsRunning,
    LoseDash,
    Halt,
    Moonfall,
    Launch,
    ComesToTheGround,
    EndsTheBounce,
    AlongHerFacing,
    LeapLetGo,
}

impl Effect {
    #[must_use]
    pub const fn follows_the_change_of_action(self) -> bool {
        matches!(self, Self::LeapLetGo)
    }
}

pub(crate) struct Entering {
    pub into: PoseSet,
    pub from: Part<Action>,
    pub effect: Effect,
}

impl Entering {
    #[must_use]
    pub(crate) fn on(&self, was: Action, now: Pose) -> bool {
        self.from.holds(was) && self.into.contains(now)
    }
}

pub(crate) struct Beat {
    pub row: RowId,
    pub unless: &'static [&'static [Test]],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub enum AimStep {
    KeepsPlace,
    StepsForward,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum AnimationHandover {
    NoHandover,
    HandedOver,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RowPlace {
    Pad,
    Last,
}

pub(crate) struct Row {
    pub id: RowId,
    pub needs: &'static [Test],
    pub next: Next,
    pub effects: &'static [Effect],
    pub beats: &'static [RowId],
    pub beats_unless: Option<Beat>,
    pub aim_step: AimStep,
    pub place: RowPlace,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum RowId {
    DownPressed,
    JumpPressed,
    UpPressed,
    BackPressed,
    ShootPressed,
    BackShootAndAnAimButtonHeld,
    BackAndBothAimButtonsHeld,
    BackAndShootHeld,
    BackAndAnAimButtonHeld,
    ForwardAndAnAimButtonHeld,
    ForwardWithUpOrDownHeld,
    ForwardWithUpDownOrAnAimButtonHeld,
    ForwardAndShootHeld,
    ForwardAndJumpHeld,
    BothAimButtonsHeld,
    ForwardHeld,
    BackHeld,
    UpHeld,
    AimUpOrAimDownHeld,
    UpDownOrAnAimButtonHeld,
    ShootHeld,
    ShootWithUpDownOrAnAimButtonHeld,
    JumpHeld,
    GunStowedJumpHeld,
    JumpAndForwardHeld,
    JumpWithUpDownOrAnAimButtonHeld,
    JumpAndBackHeld,
    BackAndJumpHeld,
    AimingDownDownPressed,
    AimingDownFacingRightForwardJumpAndShootHeld,
    AimingDownJumpHeldAlone,
    JumpPressedWithTheSpringBall,
    JumpPressedWithoutTheSpringBall,
    RightHeld,
    LeftHeld,
    OffTheGroundWithTheSpringBall,
    AimedUpOrDownForwardForwardHeldAndJumpPressed,
    AimedForwardForwardAndJumpHeld,
    AnyButtonHeld,
    NothingHeld,
    CrouchedTurningAimedNothingHeld,
    WalksShootAndAnAimButtonHeld,
    WalksAndShootHeld,
    LooksHeld,
    WalksHeld,
    AnythingElse,
    AnythingElseMoving,
    AnythingElseAtRest,
    AnythingElseAtRestAimed,
    AnythingElseFallingAimed,
    AnythingElseOnTheGround,
    InTheAirWithoutTheSpringBall,
    AnythingElseWithTheSpin,
    AnythingOrNothingHeld,
    WallStopAimedUp,
    WallStop,
    WallKick,
    FloorFromALeap,
    FloorFiring,
    FloorFromAJump,
    FloorFromASpin,
    FloorBouncing,
    FloorComingToRest,
    NoFloorUprightOrCrouched,
    NoFloorBall,
    Ceiling,
    TakingOffEnds,
    CrouchedTurnEnds,
    GroundTurnEnds,
    JumpTurnEndsAimedForward,
    JumpTurnEnds,
    FallTurnEnds,
    MoonwalkJumpTurnEnds,
    CrouchingEnds,
    StandingUpEnds,
    MorphingEndsSpringBallInTheAir,
    MorphingEndsSpringBall,
    MorphingEndsInTheAir,
    MorphingEnds,
    LandingEnds,
    UnmorphingEnds,
}

pub(crate) const AIM: Buttons = Buttons(button::AIM_UP.0 | button::AIM_DOWN.0);
pub(crate) const UP_DOWN: Buttons = Buttons(button::UP.0 | button::DOWN.0);
pub(crate) const UDA: Buttons = Buttons(UP_DOWN.0 | AIM.0);

pub(crate) const NO_CHANGE: Row = Row {
    id: RowId::AnythingElse,
    needs: &[],
    next: KEEP_POSE,
    effects: &[],
    beats: &[],
    beats_unless: None,
    aim_step: AimStep::KeepsPlace,
    place: RowPlace::Pad,
};

pub(crate) const KEEP_POSE: Next = Next {
    body: None,
    action: None,
    facing: NextFacing::Kept,
    aim: &[],
    gun: None,
    legs: None,
    lower: None,
};

pub(crate) const TO_STILL: Next = Next {
    body: Some(Body::Upright),
    action: Some(Action::Still),
    facing: NextFacing::Kept,
    aim: FORWARD_AIM,
    gun: Some(Gun::Stowed),
    legs: Some(Legs::Together),
    lower: None,
};

pub(crate) const LOWERS_NOTHING: Option<Lowers> = Some(Lowers::Nothing);
pub(crate) const TO_RUNNING: Next = Next {
    action: Some(Action::Running),
    ..TO_STILL
};
pub(crate) const TO_JUMPING: Next = Next {
    action: Some(Action::Jumping),
    ..TO_STILL
};
pub(crate) const TO_FALLING: Next = Next {
    action: Some(Action::Falling),
    ..TO_STILL
};
pub(crate) const TO_SPINNING: Next = Next {
    action: Some(Action::Spinning),
    ..TO_STILL
};
pub(crate) const TO_TAKING_OFF: Next = Next {
    action: Some(Action::TakingOff),
    ..TO_STILL
};
pub(crate) const TO_MOONWALKING: Next = Next {
    action: Some(Action::Moonwalking),
    ..TO_STILL
};
pub(crate) const TO_CROUCHING: Next = Next {
    body: Some(Body::Crouched),
    action: Some(Action::Crouching),
    lower: Some(Lowers::Crouch),
    ..TO_STILL
};
pub(crate) const TO_MORPHING: Next = Next {
    body: Some(Body::Ball),
    action: Some(Action::Morphing),
    lower: Some(Lowers::Morph),
    ..TO_STILL
};
pub(crate) const TO_TURNING: Next = Next {
    action: Some(Action::Turning(Turn::Ground)),
    facing: NextFacing::Back,
    aim: &[],
    ..TO_STILL
};

pub(crate) const FORWARD_AIM: &[Aiming] = &[Aiming {
    when: &[],
    aim: Aim::Forward,
}];
pub(crate) const UP_AIM: &[Aiming] = &[Aiming {
    when: &[],
    aim: Aim::Up,
}];
pub(crate) const AIM_UP_ELSE_DOWN: &[Aiming] = &[
    Aiming {
        when: &[Test::Held(button::AIM_UP)],
        aim: Aim::UpForward,
    },
    Aiming {
        when: &[],
        aim: Aim::DownForward,
    },
];
pub(crate) const DOWN_TO_FORWARD: &[Aiming] = &[Aiming {
    when: &[Test::Aimed(&[Aim::Down])],
    aim: Aim::Forward,
}];

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Met {
    Wall,
    WallKick,
    Floor,
    NoFloor,
    Ceiling,
}
