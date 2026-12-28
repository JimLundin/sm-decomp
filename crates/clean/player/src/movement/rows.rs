use crate::movement::knockback::Push;
use crate::movement::rules::{Gait, Lowers};
use crate::pose::{Action, Aim, Body, Gun, Legs, Part, Pose, PoseSet, Turn};
use types::button::{self, JUMP, LEFT, RIGHT, RUN, SHOOT};
use types::{Buttons, Facing, Item, Side};

pub(crate) const FORWARD: Buttons = Buttons(0x200);
pub(crate) const BACK: Buttons = Buttons(0x400);
pub(crate) const SIDES: Buttons = LEFT.union(RIGHT);
pub(crate) const PAD: Buttons = RUN.union(JUMP).union(SHOOT).union(SIDES).union(UDA);

struct RelativeDirections {
    forward: Buttons,
    back: Buttons,
}

#[must_use]
pub(crate) const fn seen(pad: Buttons, facing: Facing) -> Buttons {
    let directions = match facing {
        Facing::Left => RelativeDirections {
            forward: LEFT,
            back: RIGHT,
        },
        Facing::Right | Facing::Screen => RelativeDirections {
            forward: RIGHT,
            back: LEFT,
        },
    };
    let forward = if pad.has_any(directions.forward) {
        FORWARD
    } else {
        Buttons(0)
    };
    let back = if pad.has_any(directions.back) {
        BACK
    } else {
        Buttons(0)
    };
    pad.intersection(PAD).union(forward).union(back)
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
    pub(crate) fn pose_from(self, previous: Pose, aim: Option<Aim>) -> Pose {
        let facing = match self.facing {
            NextFacing::Kept => previous.facing,
            NextFacing::Back => previous.facing.back(),
            NextFacing::To(side) => side,
        };
        Pose {
            body: self.body.unwrap_or(previous.body),
            action: self.action.unwrap_or(previous.action),
            facing,
            aim: aim.unwrap_or(previous.aim),
            gun: self.gun.unwrap_or(previous.gun),
            legs: self.legs.unwrap_or(previous.legs),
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
    BackShootHeld,
    BackAimHeld,
    ForwardAimHeld,
    ForwardVerticalHeld,
    ForwardWithUpDownOrAnAimButtonHeld,
    ForwardShootHeld,
    ForwardJumpHeld,
    DualAimHeld,
    ForwardHeld,
    BackHeld,
    UpHeld,
    AimHeld,
    UpDownOrAnAimButtonHeld,
    ShootHeld,
    ShootWithUpDownOrAnAimButtonHeld,
    JumpHeld,
    GunStowedJumpHeld,
    JumpAndForwardHeld,
    JumpWithUpDownOrAnAimButtonHeld,
    JumpAndBackHeld,
    BackJumpHeld,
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
    RunningFallback,
    AnythingElseAtRestAimed,
    AimedFallFallback,
    GroundedBallFallback,
    InTheAirWithoutTheSpringBall,
    AnythingElseWithTheSpin,
    ShapingFallback,
    WallStopAimedUp,
    WallStop,
    WallKick,
    FloorFromALeap,
    FloorFiring,
    FloorFromAJump,
    FloorFromASpin,
    FloorBouncing,
    BallFloorRest,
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
    MorphingEndsAirborne,
    MorphingEnds,
    LandingEnds,
    UnmorphingEnds,
}

pub(crate) const AIM: Buttons = button::AIM_UP.union(button::AIM_DOWN);
pub(crate) const UP_DOWN: Buttons = button::UP.union(button::DOWN);
pub(crate) const UDA: Buttons = UP_DOWN.union(AIM);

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
pub(crate) const DIAGONAL_AIM: &[Aiming] = &[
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
