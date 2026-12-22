use crate::movement::rows::BuildSpeed;
use crate::movement::rows::{
    AIM, AIM_UP_ELSE_DOWN, Aiming, BACK, Beat, Class, Doing, Drift, Effect, Entering, FORWARD,
    FORWARD_AIM, Footing, KEEP_POSE, LOWERS_NOTHING, Moves, NO_CHANGE, Next, NextFacing, Row,
    RowId, Situation, TO_CROUCHING, TO_FALLING, TO_JUMPING, TO_MOONWALKING, TO_MORPHING,
    TO_RUNNING, TO_SPINNING, TO_STILL, TO_TAKING_OFF, TO_TURNING, Test, UDA, UP_AIM, UP_DOWN,
};
use crate::movement::rules::Gait;
use crate::pose::{Action, Aim, Body, Gun, LandedFrom, Legs, Part, Pose, PoseSet, Turn};
use types::button::{self as key, AIM_DOWN, AIM_UP, DOWN, LEFT, RIGHT, SHOOT, UP};
use types::{Buttons, Facing, Item, Side};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct UnknownPose(pub Pose);

pub(crate) fn classify(pose: Pose) -> Result<&'static Situation, UnknownPose> {
    CLASSES
        .iter()
        .find(|c| c.poses.contains(pose))
        .map(|c| c.is)
        .ok_or(UnknownPose(pose))
}

const BODY_UPRIGHT: Part<Body> = Part::OneOf(&[Body::Upright]);
const BODY_CROUCHED: Part<Body> = Part::OneOf(&[Body::Crouched]);
const BALLS: Part<Body> = Part::OneOf(&[Body::Ball, Body::SpringBall]);
const GROUND_TURNS: &[Action] = &[
    Action::Turning(Turn::Ground),
    Action::Turning(Turn::MoonwalkJump),
];
pub(crate) static ENTERING: &[Entering] = &[
    Entering {
        into: PoseSet::doing(BODY_CROUCHED, &[Action::Unmorphing]),
        from: Part::AnyBut(&[Action::Unmorphing]),
        effect: Effect::EndsTheBounce,
    },
    Entering {
        into: PoseSet::doing(BODY_UPRIGHT, &[Action::Jumping]),
        from: Part::AnyBut(&[Action::Jumping]),
        effect: Effect::Launch,
    },
    Entering {
        into: PoseSet::doing(
            Part::OneOf(&[Body::Upright, Body::Ball, Body::SpringBall]),
            &[Action::Falling],
        ),
        from: Part::AnyBut(&[Action::Falling]),
        effect: Effect::Launch,
    },
];

pub(crate) static CLASSES: &[Class] = &[
    Class {
        poses: PoseSet::doing(BODY_CROUCHED, &[Action::Crouching, Action::Unmorphing]),
        is: &SHAPING,
    },
    Class {
        poses: PoseSet::doing(BODY_UPRIGHT, &[Action::StandingUp]),
        is: &SHAPING,
    },
    Class {
        poses: PoseSet::doing(BALLS, &[Action::Morphing]),
        is: &SHAPING,
    },
    Class {
        poses: PoseSet::doing(BALLS, &[Action::Jumping]),
        is: &HOP,
    },
    Class {
        poses: PoseSet::doing(BALLS, &[Action::Rolling]),
        is: &ROLLING,
    },
    Class {
        poses: PoseSet::doing(BALLS, &[Action::Still]),
        is: &RESTING,
    },
    Class {
        poses: PoseSet::doing(BALLS, &[Action::Falling]),
        is: &BALL_IN_AIR,
    },
    Class {
        poses: PoseSet::doing(BODY_CROUCHED, &[Action::Turning(Turn::Ground)]),
        is: &TURNING_ON,
    },
    Class {
        poses: PoseSet::doing(
            BODY_UPRIGHT,
            &[Action::Turning(Turn::Jump), Action::Turning(Turn::Fall)],
        ),
        is: &TURNING_ON,
    },
    Class {
        poses: PoseSet {
            aim: Part::OneOf(&[Aim::UpForward]),
            ..PoseSet::doing(BODY_UPRIGHT, GROUND_TURNS)
        },
        is: &TURNING_ON,
    },
    Class {
        poses: PoseSet::doing(BODY_UPRIGHT, GROUND_TURNS),
        is: &TURNING,
    },
    Class {
        poses: PoseSet::doing(BODY_CROUCHED, &[Action::Still]),
        is: &CROUCHED,
    },
    Class {
        poses: PoseSet::doing(BODY_UPRIGHT, &[Action::Running]),
        is: &RUNNING,
    },
    Class {
        poses: PoseSet::doing(BODY_UPRIGHT, &[Action::TakingOff]),
        is: &TAKING_OFF,
    },
    Class {
        poses: PoseSet::doing(BODY_UPRIGHT, &[Action::Jumping]),
        is: &STRAIGHT_JUMP,
    },
    Class {
        poses: PoseSet::doing(BODY_UPRIGHT, &[Action::Spinning]),
        is: &SPINNING,
    },
    Class {
        poses: PoseSet::doing(BODY_UPRIGHT, &[Action::Falling]),
        is: &FALLING,
    },
    Class {
        poses: PoseSet::doing(BODY_UPRIGHT, &[Action::Moonwalking]),
        is: &MOONWALKING,
    },
    Class {
        poses: PoseSet::doing(BODY_UPRIGHT, &[Action::WallJumping]),
        is: &WALL_JUMPING,
    },
    Class {
        poses: PoseSet::doing(BODY_UPRIGHT, &[Action::AgainstWall]),
        is: &AGAINST_WALL,
    },
    Class {
        poses: PoseSet::doing(BODY_UPRIGHT, &[Action::Recoiling]),
        is: &RECOILING,
    },
    Class {
        poses: PoseSet::doing(BODY_UPRIGHT, &[Action::Leaping]),
        is: &LEAPING,
    },
    Class {
        poses: PoseSet {
            facing: Part::OneOf(&[Facing::Screen]),
            ..PoseSet::doing(BODY_UPRIGHT, &[Action::Still])
        },
        is: &FACING_THE_SCREEN,
    },
    Class {
        poses: PoseSet::doing(
            BODY_UPRIGHT,
            &[
                Action::Still,
                Action::Landing(LandedFrom::Jump),
                Action::Landing(LandedFrom::Spin),
            ],
        ),
        is: &STANDING,
    },
];

const UP_ELSE_DOWN: &[Aiming] = &[
    Aiming {
        when: &[Test::Held(UP)],
        aim: Aim::UpForward,
    },
    Aiming {
        when: &[],
        aim: Aim::DownForward,
    },
];
const AIM_DOWN_ELSE_UP: &[Aiming] = &[
    Aiming {
        when: &[Test::Held(AIM_DOWN)],
        aim: Aim::DownForward,
    },
    Aiming {
        when: &[],
        aim: Aim::UpForward,
    },
];
const CROUCH_AIM: &[Aiming] = &[
    Aiming {
        when: &[Test::Held(AIM_UP), Test::Held(AIM_DOWN)],
        aim: Aim::Up,
    },
    Aiming {
        when: &[Test::Held(AIM_UP)],
        aim: Aim::UpForward,
    },
    Aiming {
        when: &[Test::Held(AIM_DOWN)],
        aim: Aim::DownForward,
    },
    Aiming {
        when: &[],
        aim: Aim::Forward,
    },
];
const TAKE_OFF_AIM: &[Aiming] = &[
    Aiming {
        when: &[Test::Held(UP)],
        aim: Aim::Up,
    },
    Aiming {
        when: &[Test::Held(AIM_UP)],
        aim: Aim::UpForward,
    },
    Aiming {
        when: &[Test::Held(AIM_DOWN)],
        aim: Aim::DownForward,
    },
    Aiming {
        when: &[],
        aim: Aim::Forward,
    },
];
const AIR_AIM: &[Aiming] = &[
    Aiming {
        when: &[Test::Held(FORWARD), Test::Held(UP)],
        aim: Aim::UpForward,
    },
    Aiming {
        when: &[Test::Held(FORWARD), Test::Held(DOWN)],
        aim: Aim::DownForward,
    },
    Aiming {
        when: &[Test::Held(UP)],
        aim: Aim::Up,
    },
    Aiming {
        when: &[Test::Held(DOWN)],
        aim: Aim::Down,
    },
    Aiming {
        when: &[Test::Held(AIM_UP)],
        aim: Aim::UpForward,
    },
    Aiming {
        when: &[Test::Held(AIM_DOWN)],
        aim: Aim::DownForward,
    },
    Aiming {
        when: &[],
        aim: Aim::Forward,
    },
];
const UP_DOWN_AIM: &[Aiming] = &[
    Aiming {
        when: &[Test::Held(UP)],
        aim: Aim::Up,
    },
    Aiming {
        when: &[Test::Held(DOWN)],
        aim: Aim::Down,
    },
    Aiming {
        when: &[Test::Held(AIM_UP)],
        aim: Aim::UpForward,
    },
    Aiming {
        when: &[],
        aim: Aim::DownForward,
    },
];
const SPIN_AIM: &[Aiming] = &[
    Aiming {
        when: &[Test::Held(UP)],
        aim: Aim::Up,
    },
    Aiming {
        when: &[Test::Held(AIM_UP)],
        aim: Aim::UpForward,
    },
    Aiming {
        when: &[Test::Held(AIM_DOWN)],
        aim: Aim::DownForward,
    },
    Aiming {
        when: &[],
        aim: Aim::Down,
    },
];
const MOON_AIM: &[Aiming] = &[
    Aiming {
        when: &[
            Test::Held(AIM_UP),
            Test::Held(AIM_DOWN),
            Test::Faces(Side::Left),
        ],
        aim: Aim::UpForward,
    },
    Aiming {
        when: &[Test::Held(AIM_UP), Test::Held(AIM_DOWN)],
        aim: Aim::DownForward,
    },
    Aiming {
        when: &[Test::Held(AIM_UP)],
        aim: Aim::UpForward,
    },
    Aiming {
        when: &[],
        aim: Aim::DownForward,
    },
];
const TURN_IN_THE_AIR: &[Aiming] = &[Aiming {
    when: &[Test::Aimed(&[Aim::DownForward])],
    aim: Aim::Down,
}];
const STANDS_FORWARD: &[Aiming] = &[Aiming {
    when: &[Test::Action(&[Action::Still])],
    aim: Aim::Forward,
}];

const TO_TURNING_IN_A_JUMP: Next = Next {
    action: Some(Action::Turning(Turn::Jump)),
    aim: TURN_IN_THE_AIR,
    ..TO_TURNING
};
const TO_TURNING_IN_A_FALL: Next = Next {
    action: Some(Action::Turning(Turn::Fall)),
    aim: TURN_IN_THE_AIR,
    ..TO_TURNING
};
const TO_MOONWALK_TURN: Next = Next {
    facing: NextFacing::Kept,
    ..TO_TURNING
};
const TO_UNMORPHING: Next = Next {
    body: Some(Body::Crouched),
    action: Some(Action::Unmorphing),
    lower: LOWERS_NOTHING,
    ..TO_STILL
};
const TO_ROLLING: Next = Next {
    body: None,
    action: Some(Action::Rolling),
    ..TO_STILL
};

const ANY_BUTTON: Buttons = Buttons(u16::MAX);
const NAMED: Buttons = Buttons(FORWARD.0 | BACK.0 | SHOOT.0 | UDA.0);

static FACING_THE_SCREEN: Situation = Situation {
    doing: Doing::Standing,
    moves: Moves::HaltsAfterDash,
    footing: Footing::OnHerFeet,
    rows: &[
        Row {
            id: RowId::RightHeld,
            needs: &[Test::Held(RIGHT)],
            next: Next {
                facing: NextFacing::To(Facing::Right),
                ..TO_TURNING
            },
            effects: &[Effect::TurnRound],
            beats: &[RowId::LeftHeld],
            ..NO_CHANGE
        },
        Row {
            id: RowId::LeftHeld,
            needs: &[Test::Held(LEFT)],
            next: Next {
                facing: NextFacing::To(Facing::Left),
                ..TO_TURNING
            },
            effects: &[Effect::TurnRound],
            ..NO_CHANGE
        },
    ],
    last: Row {
        id: RowId::AnythingElse,
        effects: &[Effect::EndSkid],
        ..NO_CHANGE
    },
};

static STANDING: Situation = Situation {
    doing: Doing::Standing,
    moves: Moves::HaltsAfterDash,
    footing: Footing::OnHerFeet,
    rows: &[
        Row {
            id: RowId::DownPressed,
            needs: &[Test::Pressed(DOWN)],
            next: Next {
                aim: CROUCH_AIM,
                ..TO_CROUCHING
            },
            ..NO_CHANGE
        },
        Row {
            id: RowId::JumpPressed,
            needs: &[Test::Pressed(key::JUMP)],
            next: Next {
                aim: TAKE_OFF_AIM,
                ..TO_TAKING_OFF
            },
            effects: &[Effect::Rise],
            beats: &[RowId::DownPressed],
            ..NO_CHANGE
        },
        Row {
            id: RowId::BackShootAndAnAimButtonHeld,
            needs: &[Test::Held(BACK), Test::Held(SHOOT), Test::Held(AIM)],
            next: Next {
                facing: NextFacing::Back,
                aim: AIM_DOWN_ELSE_UP,
                ..TO_MOONWALKING
            },
            beats: &[RowId::BackAndBothAimButtonsHeld],
            ..NO_CHANGE
        },
        Row {
            id: RowId::BackAndBothAimButtonsHeld,
            needs: &[Test::Held(BACK), Test::Held(AIM_UP), Test::Held(AIM_DOWN)],
            next: TO_TURNING,
            effects: &[Effect::TurnRound],
            ..NO_CHANGE
        },
        Row {
            id: RowId::BackAndShootHeld,
            needs: &[Test::Held(BACK), Test::Held(SHOOT)],
            next: Next {
                facing: NextFacing::Back,
                ..TO_MOONWALKING
            },
            ..NO_CHANGE
        },
        Row {
            id: RowId::ForwardAndAnAimButtonHeld,
            needs: &[Test::Held(FORWARD), Test::Held(AIM)],
            next: Next {
                aim: AIM_UP_ELSE_DOWN,
                ..TO_RUNNING
            },
            beats: &[RowId::ForwardWithUpOrDownHeld],
            ..NO_CHANGE
        },
        Row {
            id: RowId::ForwardWithUpOrDownHeld,
            needs: &[Test::Held(FORWARD), Test::Held(UP_DOWN)],
            next: Next {
                aim: UP_ELSE_DOWN,
                ..TO_RUNNING
            },
            beats: &[RowId::BackAndShootHeld],
            ..NO_CHANGE
        },
        Row {
            id: RowId::BothAimButtonsHeld,
            needs: &[Test::Held(AIM_UP), Test::Held(AIM_DOWN)],
            next: Next {
                aim: UP_AIM,
                ..TO_STILL
            },
            beats: &[
                RowId::BackAndShootHeld,
                RowId::ForwardAndAnAimButtonHeld,
                RowId::ForwardWithUpOrDownHeld,
            ],
            ..NO_CHANGE
        },
        Row {
            id: RowId::ForwardHeld,
            needs: &[Test::Held(FORWARD)],
            next: TO_RUNNING,
            ..NO_CHANGE
        },
        Row {
            id: RowId::UpHeld,
            needs: &[Test::Held(UP)],
            next: Next {
                aim: UP_AIM,
                ..TO_STILL
            },
            beats: &[RowId::AimUpOrAimDownHeld],
            ..NO_CHANGE
        },
        Row {
            id: RowId::AimUpOrAimDownHeld,
            needs: &[Test::Held(AIM)],
            next: Next {
                aim: AIM_UP_ELSE_DOWN,
                ..TO_STILL
            },
            ..NO_CHANGE
        },
        Row {
            id: RowId::BackHeld,
            needs: &[Test::Held(BACK)],
            next: TO_TURNING,
            effects: &[Effect::TurnRound],
            beats: &[RowId::UpHeld, RowId::AimUpOrAimDownHeld, RowId::ForwardHeld],
            ..NO_CHANGE
        },
    ],
    last: Row {
        id: RowId::AnythingElse,
        next: Next {
            aim: STANDS_FORWARD,
            ..KEEP_POSE
        },
        effects: &[Effect::EndSkid],
        ..NO_CHANGE
    },
};

static RUNNING: Situation = Situation {
    doing: Doing::Running,
    moves: Moves::Build(BuildSpeed {
        gait: Gait::Running,
        drift: Drift::Ground,
    }),
    footing: Footing::OnHerFeet,
    rows: &[
        Row {
            id: RowId::DownPressed,
            needs: &[Test::Pressed(DOWN)],
            next: TO_CROUCHING,
            beats: &[RowId::JumpPressed],
            ..NO_CHANGE
        },
        Row {
            id: RowId::JumpPressed,
            needs: &[Test::Pressed(key::JUMP)],
            next: TO_SPINNING,
            effects: &[Effect::Rise],
            ..NO_CHANGE
        },
        Row {
            id: RowId::ForwardAndShootHeld,
            needs: &[Test::Held(FORWARD), Test::Held(SHOOT)],
            next: Next {
                gun: Some(Gun::Drawn),
                ..TO_RUNNING
            },
            ..NO_CHANGE
        },
        Row {
            id: RowId::ForwardAndAnAimButtonHeld,
            needs: &[Test::Held(FORWARD), Test::Held(AIM)],
            next: Next {
                aim: AIM_UP_ELSE_DOWN,
                ..TO_RUNNING
            },
            beats: &[RowId::ForwardWithUpOrDownHeld, RowId::ForwardAndShootHeld],
            ..NO_CHANGE
        },
        Row {
            id: RowId::ForwardWithUpOrDownHeld,
            needs: &[Test::Held(FORWARD), Test::Held(UP_DOWN)],
            next: Next {
                aim: UP_ELSE_DOWN,
                ..TO_RUNNING
            },
            beats: &[RowId::ForwardAndShootHeld],
            ..NO_CHANGE
        },
        Row {
            id: RowId::ForwardHeld,
            needs: &[Test::Held(FORWARD)],
            next: Next {
                gun: None,
                ..TO_RUNNING
            },
            beats: &[RowId::BackHeld],
            ..NO_CHANGE
        },
        Row {
            id: RowId::UpHeld,
            needs: &[Test::Held(UP)],
            next: Next {
                aim: UP_AIM,
                ..TO_STILL
            },
            beats: &[RowId::AimUpOrAimDownHeld],
            ..NO_CHANGE
        },
        Row {
            id: RowId::AimUpOrAimDownHeld,
            needs: &[Test::Held(AIM)],
            next: Next {
                aim: AIM_UP_ELSE_DOWN,
                ..TO_STILL
            },
            ..NO_CHANGE
        },
        Row {
            id: RowId::BackHeld,
            needs: &[Test::Held(BACK)],
            next: TO_TURNING,
            effects: &[Effect::TurnRound],
            beats: &[RowId::UpHeld, RowId::AimUpOrAimDownHeld],
            ..NO_CHANGE
        },
        Row {
            id: RowId::AnythingElseMoving,
            needs: &[Test::Moving],
            effects: &[Effect::AsRunning],
            aim_step: crate::movement::rows::AimStep::StepsForward,
            place: crate::movement::rows::RowPlace::Last,
            ..NO_CHANGE
        },
    ],
    last: Row {
        id: RowId::AnythingElseAtRest,
        next: TO_STILL,
        effects: &[Effect::AsRunning],
        ..NO_CHANGE
    },
};

static TAKING_OFF: Situation = Situation {
    doing: Doing::TakingOff,
    moves: Moves::TakeOff,
    footing: Footing::OnHerFeet,
    rows: &[
        Row {
            id: RowId::JumpAndForwardHeld,
            needs: &[Test::Held(key::JUMP), Test::Held(FORWARD)],
            next: Next {
                legs: Some(Legs::Striding),
                ..TO_JUMPING
            },
            ..NO_CHANGE
        },
        Row {
            id: RowId::JumpWithUpDownOrAnAimButtonHeld,
            needs: &[Test::Held(key::JUMP), Test::Held(UDA)],
            next: Next {
                aim: UP_DOWN_AIM,
                ..TO_JUMPING
            },
            beats: &[RowId::JumpAndForwardHeld],
            ..NO_CHANGE
        },
        Row {
            id: RowId::JumpAndBackHeld,
            needs: &[Test::Held(key::JUMP), Test::Held(BACK)],
            next: TO_TURNING_IN_A_JUMP,
            effects: &[Effect::TurnRound],
            beats: &[
                RowId::JumpWithUpDownOrAnAimButtonHeld,
                RowId::JumpAndForwardHeld,
            ],
            ..NO_CHANGE
        },
        Row {
            id: RowId::ShootHeld,
            needs: &[Test::Held(SHOOT)],
            next: Next {
                gun: Some(Gun::Drawn),
                ..TO_JUMPING
            },
            ..NO_CHANGE
        },
    ],
    last: Row {
        id: RowId::AnythingElse,
        effects: &[Effect::AsRunning],
        ..NO_CHANGE
    },
};

static STRAIGHT_JUMP: Situation = Situation {
    doing: Doing::StraightJump,
    moves: Moves::Build(BuildSpeed {
        gait: Gait::StraightJump,
        drift: Drift::Air,
    }),
    footing: Footing::OnHerFeet,
    rows: &[
        Row {
            id: RowId::AimingDownDownPressed,
            needs: &[Test::Aimed(&[Aim::Down]), Test::Pressed(DOWN)],
            next: TO_MORPHING,
            ..NO_CHANGE
        },
        Row {
            id: RowId::AimingDownFacingRightForwardJumpAndShootHeld,
            needs: &[
                Test::Aimed(&[Aim::Down]),
                Test::Faces(Side::Right),
                Test::Held(FORWARD),
                Test::Held(key::JUMP),
                Test::Held(SHOOT),
            ],
            next: Next {
                gun: Some(Gun::Drawn),
                ..TO_JUMPING
            },
            ..NO_CHANGE
        },
        Row {
            id: RowId::ForwardWithUpDownOrAnAimButtonHeld,
            needs: &[Test::Held(FORWARD), Test::Held(UDA)],
            next: Next {
                aim: AIR_AIM,
                ..TO_JUMPING
            },
            beats: &[RowId::AimingDownFacingRightForwardJumpAndShootHeld],
            ..NO_CHANGE
        },
        Row {
            id: RowId::ForwardHeld,
            needs: &[Test::Held(FORWARD)],
            next: Next {
                legs: Some(Legs::Striding),
                ..TO_JUMPING
            },
            beats: &[RowId::ShootHeld, RowId::GunStowedJumpHeld],
            ..NO_CHANGE
        },
        Row {
            id: RowId::ShootHeld,
            needs: &[Test::Held(SHOOT)],
            next: Next {
                gun: Some(Gun::Drawn),
                ..TO_JUMPING
            },
            beats: &[RowId::GunStowedJumpHeld],
            ..NO_CHANGE
        },
        Row {
            id: RowId::GunStowedJumpHeld,
            needs: &[Test::Gun(Gun::Stowed), Test::Held(key::JUMP)],
            next: TO_JUMPING,
            ..NO_CHANGE
        },
        Row {
            id: RowId::UpDownOrAnAimButtonHeld,
            needs: &[Test::Held(UDA)],
            next: Next {
                aim: AIR_AIM,
                ..TO_JUMPING
            },
            beats: &[
                RowId::ForwardHeld,
                RowId::ShootHeld,
                RowId::GunStowedJumpHeld,
            ],
            ..NO_CHANGE
        },
        Row {
            id: RowId::BackHeld,
            needs: &[Test::Held(BACK)],
            next: TO_TURNING_IN_A_JUMP,
            effects: &[Effect::TurnRound],
            beats: &[
                RowId::ForwardHeld,
                RowId::ShootHeld,
                RowId::GunStowedJumpHeld,
                RowId::UpDownOrAnAimButtonHeld,
                RowId::AimingDownJumpHeldAlone,
            ],
            beats_unless: Some(Beat {
                row: RowId::ForwardWithUpDownOrAnAimButtonHeld,
                unless: &[&[Test::Not(&Test::Held(AIM))], &[Test::Held(key::JUMP)]],
            }),
            ..NO_CHANGE
        },
        Row {
            id: RowId::AimingDownJumpHeldAlone,
            needs: &[
                Test::Aimed(&[Aim::Down]),
                Test::Held(key::JUMP),
                Test::Not(&Test::Held(NAMED)),
            ],
            beats: &[RowId::GunStowedJumpHeld],
            ..NO_CHANGE
        },
        Row {
            id: RowId::AnythingElseAtRestAimed,
            needs: &[
                Test::Not(&Test::Moving),
                Test::Aimed(&[Aim::Up, Aim::UpForward, Aim::DownForward]),
            ],
            next: Next {
                legs: Some(Legs::Striding),
                ..TO_JUMPING
            },
            effects: &[Effect::AsRunning],
            place: crate::movement::rows::RowPlace::Last,
            ..NO_CHANGE
        },
    ],
    last: Row {
        id: RowId::AnythingElse,
        effects: &[Effect::AsRunning],
        ..NO_CHANGE
    },
};

static SPINNING: Situation = Situation {
    doing: Doing::Spinning,
    moves: Moves::Build(BuildSpeed {
        gait: Gait::SpinJump,
        drift: Drift::Spin,
    }),
    footing: Footing::OnHerFeet,
    rows: &[
        Row {
            id: RowId::ShootPressed,
            needs: &[Test::Pressed(SHOOT)],
            next: Next {
                gun: Some(Gun::Drawn),
                ..TO_JUMPING
            },
            ..NO_CHANGE
        },
        Row {
            id: RowId::ShootWithUpDownOrAnAimButtonHeld,
            needs: &[Test::Held(SHOOT), Test::Held(UDA)],
            next: Next {
                aim: UP_DOWN_AIM,
                ..TO_JUMPING
            },
            beats: &[RowId::ForwardAndJumpHeld],
            ..NO_CHANGE
        },
        Row {
            id: RowId::ForwardAndJumpHeld,
            needs: &[Test::Held(FORWARD), Test::Held(key::JUMP)],
            ..NO_CHANGE
        },
        Row {
            id: RowId::UpDownOrAnAimButtonHeld,
            needs: &[Test::Held(UDA)],
            next: Next {
                aim: SPIN_AIM,
                ..TO_JUMPING
            },
            beats: &[RowId::ForwardHeld, RowId::BackHeld],
            ..NO_CHANGE
        },
        Row {
            id: RowId::BackHeld,
            needs: &[Test::Held(BACK)],
            next: Next {
                facing: NextFacing::Back,
                ..TO_SPINNING
            },
            effects: &[Effect::TurnRoundIfFacingChanges],
            ..NO_CHANGE
        },
        Row {
            id: RowId::ForwardHeld,
            needs: &[Test::Held(FORWARD)],
            beats: &[RowId::BackHeld],
            ..NO_CHANGE
        },
    ],
    last: Row {
        id: RowId::AnythingElse,
        ..NO_CHANGE
    },
};

static FALLING: Situation = Situation {
    doing: Doing::Falling,
    moves: Moves::Build(BuildSpeed {
        gait: Gait::Falling,
        drift: Drift::Air,
    }),
    footing: Footing::OnHerFeet,
    rows: &[
        Row {
            id: RowId::AimingDownDownPressed,
            needs: &[Test::Aimed(&[Aim::Down]), Test::Pressed(DOWN)],
            next: TO_MORPHING,
            ..NO_CHANGE
        },
        Row {
            id: RowId::ForwardWithUpOrDownHeld,
            needs: &[Test::Held(FORWARD), Test::Held(UP_DOWN)],
            next: Next {
                aim: UP_ELSE_DOWN,
                ..TO_FALLING
            },
            ..NO_CHANGE
        },
        Row {
            id: RowId::ShootHeld,
            needs: &[Test::Held(SHOOT)],
            next: Next {
                gun: Some(Gun::Drawn),
                ..TO_FALLING
            },
            beats: &[RowId::ForwardHeld],
            ..NO_CHANGE
        },
        Row {
            id: RowId::ForwardHeld,
            needs: &[Test::Held(FORWARD)],
            next: Next {
                gun: None,
                ..TO_FALLING
            },
            ..NO_CHANGE
        },
        Row {
            id: RowId::UpDownOrAnAimButtonHeld,
            needs: &[Test::Held(UDA)],
            next: Next {
                aim: AIR_AIM,
                ..TO_FALLING
            },
            beats: &[RowId::ShootHeld, RowId::ForwardHeld],
            ..NO_CHANGE
        },
        Row {
            id: RowId::BackHeld,
            needs: &[Test::Held(BACK)],
            next: TO_TURNING_IN_A_FALL,
            effects: &[Effect::TurnRound],
            beats: &[RowId::ShootHeld, RowId::ForwardHeld],
            beats_unless: Some(Beat {
                row: RowId::UpDownOrAnAimButtonHeld,
                unless: &[
                    &[Test::Aimed(&[Aim::Down]), Test::Held(UP_DOWN)],
                    &[Test::Gun(Gun::Drawn), Test::Held(UP_DOWN)],
                ],
            }),
            ..NO_CHANGE
        },
        Row {
            id: RowId::AnythingElseFallingAimed,
            needs: &[Test::Aimed(&[Aim::Up, Aim::UpForward, Aim::DownForward])],
            next: TO_FALLING,
            place: crate::movement::rows::RowPlace::Last,
            ..FALLING_LET_GO
        },
    ],
    last: FALLING_LET_GO,
};

const FALLING_LET_GO: Row = Row {
    effects: &[Effect::LoseDash],
    ..NO_CHANGE
};

static CROUCHED: Situation = Situation {
    doing: Doing::Crouched,
    moves: Moves::HaltsAfterDash,
    footing: Footing::OnHerFeet,
    rows: &[
        Row {
            id: RowId::DownPressed,
            needs: &[Test::Pressed(DOWN)],
            next: TO_MORPHING,
            beats: &[RowId::JumpPressed],
            ..NO_CHANGE
        },
        Row {
            id: RowId::UpPressed,
            needs: &[Test::Pressed(UP)],
            next: Next {
                action: Some(Action::StandingUp),
                aim: CROUCH_AIM,
                lower: LOWERS_NOTHING,
                ..TO_STILL
            },
            beats: &[RowId::DownPressed, RowId::JumpPressed, RowId::BackPressed],
            ..NO_CHANGE
        },
        Row {
            id: RowId::JumpPressed,
            needs: &[Test::Pressed(key::JUMP)],
            next: TO_TAKING_OFF,
            effects: &[Effect::Rise, Effect::LiftIfUnaimed],
            ..NO_CHANGE
        },
        Row {
            id: RowId::BackPressed,
            needs: &[Test::Pressed(BACK)],
            next: Next {
                body: Some(Body::Crouched),
                ..TO_TURNING
            },
            effects: &[Effect::TurnRound],
            beats: &[RowId::DownPressed, RowId::JumpPressed],
            ..NO_CHANGE
        },
        Row {
            id: RowId::ForwardAndAnAimButtonHeld,
            needs: &[Test::Held(FORWARD), Test::Held(AIM)],
            next: TO_STILL,
            ..NO_CHANGE
        },
        Row {
            id: RowId::BothAimButtonsHeld,
            needs: &[Test::Held(AIM_UP), Test::Held(AIM_DOWN)],
            next: Next {
                body: Some(Body::Crouched),
                aim: UP_AIM,
                ..TO_STILL
            },
            beats: &[RowId::ForwardAndAnAimButtonHeld],
            ..NO_CHANGE
        },
        Row {
            id: RowId::ForwardHeld,
            needs: &[Test::Held(FORWARD)],
            next: TO_STILL,
            ..NO_CHANGE
        },
        Row {
            id: RowId::AimUpOrAimDownHeld,
            needs: &[Test::Held(AIM)],
            next: Next {
                body: Some(Body::Crouched),
                aim: AIM_UP_ELSE_DOWN,
                ..TO_STILL
            },
            ..NO_CHANGE
        },
    ],
    last: Row {
        id: RowId::AnythingElse,
        next: Next {
            aim: FORWARD_AIM,
            ..KEEP_POSE
        },
        effects: &[Effect::EndSkid],
        ..NO_CHANGE
    },
};

const UP_PRESSED_UNMORPHS: Row = Row {
    id: RowId::UpPressed,
    needs: &[Test::Pressed(UP)],
    next: TO_UNMORPHING,
    beats: &[RowId::JumpPressedWithoutTheSpringBall],
    ..NO_CHANGE
};
const JUMP_PRESSED_UNMORPHS: Row = Row {
    id: RowId::JumpPressedWithoutTheSpringBall,
    needs: &[Test::Pressed(key::JUMP), Test::Body(&[Body::Ball])],
    next: TO_UNMORPHING,
    ..NO_CHANGE
};

const BALL_ON_GROUND: &[Row] = &[
    Row {
        id: RowId::JumpPressedWithTheSpringBall,
        needs: &[Test::Pressed(key::JUMP), Test::Body(&[Body::SpringBall])],
        next: Next {
            body: None,
            ..TO_JUMPING
        },
        effects: &[Effect::Rise],
        ..NO_CHANGE
    },
    Row {
        beats: &[
            RowId::JumpPressedWithTheSpringBall,
            RowId::JumpPressedWithoutTheSpringBall,
        ],
        ..UP_PRESSED_UNMORPHS
    },
    JUMP_PRESSED_UNMORPHS,
    Row {
        id: RowId::RightHeld,
        needs: &[Test::Held(RIGHT)],
        next: Next {
            facing: NextFacing::To(Facing::Right),
            ..TO_ROLLING
        },
        effects: &[Effect::TurnRoundIfFacingChanges],
        beats: &[RowId::LeftHeld],
        ..NO_CHANGE
    },
    Row {
        id: RowId::LeftHeld,
        needs: &[Test::Held(LEFT)],
        next: Next {
            facing: NextFacing::To(Facing::Left),
            ..TO_ROLLING
        },
        effects: &[Effect::TurnRoundIfFacingChanges],
        ..NO_CHANGE
    },
];

const BALL_IN_THE_AIR: &[Row] = &[
    UP_PRESSED_UNMORPHS,
    JUMP_PRESSED_UNMORPHS,
    Row {
        id: RowId::RightHeld,
        needs: &[Test::Held(RIGHT)],
        next: Next {
            facing: NextFacing::To(Facing::Right),
            ..KEEP_POSE
        },
        effects: &[Effect::TurnRoundIfFacingChanges],
        beats_unless: Some(Beat {
            row: RowId::LeftHeld,
            unless: &[
                &[Test::Body(&[Body::Ball]), Test::Faces(Side::Left)],
                &[Test::Body(&[Body::SpringBall]), Test::Faces(Side::Right)],
            ],
        }),
        ..NO_CHANGE
    },
    Row {
        id: RowId::LeftHeld,
        needs: &[Test::Held(LEFT)],
        next: Next {
            facing: NextFacing::To(Facing::Left),
            ..KEEP_POSE
        },
        effects: &[Effect::TurnRoundIfFacingChanges],
        ..NO_CHANGE
    },
    Row {
        id: RowId::OffTheGroundWithTheSpringBall,
        needs: &[Test::Body(&[Body::SpringBall])],
        effects: &[Effect::Halt],
        place: crate::movement::rows::RowPlace::Last,
        ..NO_CHANGE
    },
];

const BALL_ON_THE_HOP: &[Row] = &[
    Row {
        beats: &[],
        ..UP_PRESSED_UNMORPHS
    },
    Row {
        id: RowId::RightHeld,
        needs: &[Test::Held(RIGHT)],
        next: Next {
            facing: NextFacing::To(Facing::Right),
            ..KEEP_POSE
        },
        effects: &[Effect::TurnRoundIfFacingChanges],
        beats: &[RowId::LeftHeld],
        ..NO_CHANGE
    },
    Row {
        id: RowId::LeftHeld,
        needs: &[Test::Held(LEFT)],
        next: Next {
            facing: NextFacing::To(Facing::Left),
            ..KEEP_POSE
        },
        effects: &[Effect::TurnRoundIfFacingChanges],
        ..NO_CHANGE
    },
];

const BALL_COMES_TO_REST: Row = Row {
    id: RowId::AnythingElseOnTheGround,
    next: Next {
        body: None,
        ..TO_STILL
    },
    effects: &[Effect::Halt],
    ..NO_CHANGE
};

const BALL_KEEPS_ITS_POSE: Row = Row {
    id: RowId::InTheAirWithoutTheSpringBall,
    effects: &[Effect::AsRunning],
    ..NO_CHANGE
};

const SPRING_BALL_HALTS: Row = Row {
    id: RowId::OffTheGroundWithTheSpringBall,
    effects: &[Effect::Halt],
    ..NO_CHANGE
};

static ROLLING: Situation = Situation {
    doing: Doing::Ball,
    moves: Moves::Build(BuildSpeed {
        gait: Gait::Rolling,
        drift: Drift::Ground,
    }),
    footing: Footing::Ball,
    rows: BALL_ON_GROUND,
    last: BALL_COMES_TO_REST,
};

static RESTING: Situation = Situation {
    doing: Doing::Ball,
    moves: Moves::Rest,
    footing: Footing::Ball,
    rows: BALL_ON_GROUND,
    last: BALL_COMES_TO_REST,
};

static BALL_IN_AIR: Situation = Situation {
    doing: Doing::Ball,
    moves: Moves::Build(BuildSpeed {
        gait: Gait::Falling,
        drift: Drift::BallAir,
    }),
    footing: Footing::Ball,
    rows: BALL_IN_THE_AIR,
    last: BALL_KEEPS_ITS_POSE,
};

static HOP: Situation = Situation {
    doing: Doing::Hop,
    moves: Moves::Build(BuildSpeed {
        gait: Gait::StraightJump,
        drift: Drift::BallAir,
    }),
    footing: Footing::Ball,
    rows: BALL_ON_THE_HOP,
    last: SPRING_BALL_HALTS,
};

static TURNING: Situation = Situation {
    doing: Doing::Turning,
    moves: Moves::Build(BuildSpeed {
        gait: Gait::Turning,
        drift: Drift::Ground,
    }),
    footing: Footing::Turning,
    rows: &[
        Row {
            id: RowId::AimedUpOrDownForwardForwardHeldAndJumpPressed,
            needs: &[
                Test::Aimed(&[Aim::Up, Aim::DownForward]),
                Test::Held(FORWARD),
                Test::Pressed(key::JUMP),
            ],
            next: TO_SPINNING,
            effects: &[Effect::Rise],
            ..NO_CHANGE
        },
        Row {
            id: RowId::JumpPressed,
            needs: &[Test::Pressed(key::JUMP)],
            next: TO_TAKING_OFF,
            effects: &[Effect::Rise],
            ..NO_CHANGE
        },
        Row {
            id: RowId::AimedForwardForwardAndJumpHeld,
            needs: &[
                Test::Aimed(&[Aim::Forward]),
                Test::Held(FORWARD),
                Test::Held(key::JUMP),
            ],
            next: TO_SPINNING,
            effects: &[Effect::Rise],
            beats: &[RowId::JumpPressed],
            ..NO_CHANGE
        },
        Row {
            id: RowId::ForwardHeld,
            needs: &[Test::Held(FORWARD)],
            ..NO_CHANGE
        },
    ],
    last: Row {
        id: RowId::AnythingElse,
        effects: &[Effect::EndSkid],
        ..NO_CHANGE
    },
};

static TURNING_ON: Situation = Situation {
    doing: Doing::Turning,
    moves: Moves::Build(BuildSpeed {
        gait: Gait::Turning,
        drift: Drift::Ground,
    }),
    footing: Footing::Turning,
    rows: &[
        Row {
            id: RowId::AnyButtonHeld,
            needs: &[Test::Held(ANY_BUTTON)],
            ..NO_CHANGE
        },
        Row {
            id: RowId::CrouchedTurningAimedNothingHeld,
            needs: &[
                Test::Body(&[Body::Crouched]),
                Test::Aimed(&[Aim::Up, Aim::UpForward, Aim::DownForward, Aim::Down]),
                Test::Not(&Test::Held(ANY_BUTTON)),
            ],
            next: Next {
                body: Some(Body::Crouched),
                facing: NextFacing::To(Facing::Left),
                ..TO_STILL
            },
            effects: &[Effect::EndSkid],
            ..NO_CHANGE
        },
    ],
    last: Row {
        id: RowId::NothingHeld,
        effects: &[Effect::EndSkid],
        ..NO_CHANGE
    },
};

static SHAPING: Situation = Situation {
    doing: Doing::Shaping,
    moves: Moves::DashKeepingSpeeds,
    footing: Footing::ChangingShape,
    rows: &[],
    last: Row {
        id: RowId::AnythingOrNothingHeld,
        ..NO_CHANGE
    },
};

static MOONWALKING: Situation = Situation {
    doing: Doing::Moonwalking,
    moves: Moves::Build(BuildSpeed {
        gait: Gait::Moonwalking,
        drift: Drift::Ground,
    }),
    footing: Footing::OnHerFeet,
    rows: &[
        Row {
            id: RowId::DownPressed,
            needs: &[Test::Pressed(DOWN)],
            next: Next {
                facing: NextFacing::Back,
                ..TO_CROUCHING
            },
            beats: &[RowId::JumpPressed],
            ..NO_CHANGE
        },
        Row {
            id: RowId::JumpPressed,
            needs: &[Test::Pressed(key::JUMP)],
            next: Next {
                action: Some(Action::Turning(Turn::MoonwalkJump)),
                ..TO_MOONWALK_TURN
            },
            effects: &[Effect::TurnRound],
            ..NO_CHANGE
        },
        Row {
            id: RowId::WalksShootAndAnAimButtonHeld,
            needs: &[Test::Held(FORWARD), Test::Held(SHOOT), Test::Held(AIM)],
            next: Next {
                aim: MOON_AIM,
                ..TO_MOONWALKING
            },
            ..NO_CHANGE
        },
        Row {
            id: RowId::WalksAndShootHeld,
            needs: &[Test::Held(FORWARD), Test::Held(SHOOT)],
            next: TO_MOONWALKING,
            ..NO_CHANGE
        },
        Row {
            id: RowId::LooksHeld,
            needs: &[Test::Held(BACK)],
            next: Next {
                facing: NextFacing::Back,
                ..TO_RUNNING
            },
            beats: &[RowId::WalksHeld],
            ..NO_CHANGE
        },
        Row {
            id: RowId::WalksHeld,
            needs: &[Test::Held(FORWARD)],
            next: TO_MOONWALK_TURN,
            effects: &[Effect::TurnRound],
            ..NO_CHANGE
        },
    ],
    last: Row {
        id: RowId::AnythingElse,
        next: Next {
            facing: NextFacing::Back,
            ..TO_STILL
        },
        effects: &[Effect::EndSkid],
        ..NO_CHANGE
    },
};

static WALL_JUMPING: Situation = Situation {
    doing: Doing::WallJumping,
    moves: Moves::Build(BuildSpeed {
        gait: Gait::SpinJump,
        drift: Drift::WallJump,
    }),
    footing: Footing::OnHerFeet,
    rows: &[
        Row {
            id: RowId::DownPressed,
            needs: &[Test::Pressed(DOWN)],
            next: TO_MORPHING,
            ..NO_CHANGE
        },
        Row {
            id: RowId::ShootHeld,
            needs: &[Test::Held(SHOOT)],
            next: Next {
                gun: Some(Gun::Drawn),
                ..TO_JUMPING
            },
            beats: &[RowId::JumpHeld],
            ..NO_CHANGE
        },
        Row {
            id: RowId::AimUpOrAimDownHeld,
            needs: &[Test::Held(AIM)],
            next: Next {
                aim: AIM_UP_ELSE_DOWN,
                ..TO_JUMPING
            },
            beats: &[RowId::ShootHeld, RowId::JumpHeld],
            ..NO_CHANGE
        },
        Row {
            id: RowId::BackHeld,
            needs: &[Test::Held(BACK)],
            next: Next {
                facing: NextFacing::Back,
                ..TO_SPINNING
            },
            effects: &[Effect::TurnRoundIfFacingChanges],
            beats: &[RowId::ShootHeld, RowId::AimUpOrAimDownHeld, RowId::JumpHeld],
            ..NO_CHANGE
        },
        Row {
            id: RowId::JumpHeld,
            needs: &[Test::Held(key::JUMP)],
            ..NO_CHANGE
        },
        Row {
            id: RowId::AnythingElseWithTheSpin,
            needs: &[Test::With(&[Item::ScrewAttack, Item::SpaceJump])],
            next: TO_SPINNING,
            place: crate::movement::rows::RowPlace::Last,
            ..NO_CHANGE
        },
    ],
    last: Row {
        id: RowId::AnythingElse,
        next: TO_SPINNING,
        effects: &[Effect::Halt],
        ..NO_CHANGE
    },
};

static AGAINST_WALL: Situation = Situation {
    doing: Doing::AgainstWall,
    moves: Moves::HaltsAfterDash,
    footing: Footing::OnHerFeet,
    rows: &[
        Row {
            id: RowId::DownPressed,
            needs: &[Test::Pressed(DOWN)],
            next: TO_CROUCHING,
            ..NO_CHANGE
        },
        Row {
            id: RowId::JumpPressed,
            needs: &[Test::Pressed(key::JUMP)],
            next: TO_TAKING_OFF,
            effects: &[Effect::Rise],
            beats: &[RowId::DownPressed],
            ..NO_CHANGE
        },
        Row {
            id: RowId::BackAndAnAimButtonHeld,
            needs: &[Test::Held(BACK), Test::Held(AIM)],
            next: Next {
                facing: NextFacing::Back,
                aim: AIM_DOWN_ELSE_UP,
                ..TO_MOONWALKING
            },
            ..NO_CHANGE
        },
        Row {
            id: RowId::ForwardWithUpOrDownHeld,
            needs: &[Test::Held(FORWARD), Test::Held(UP_DOWN)],
            next: Next {
                aim: UP_ELSE_DOWN,
                ..TO_RUNNING
            },
            beats: &[RowId::DownPressed, RowId::BackAndAnAimButtonHeld],
            ..NO_CHANGE
        },
        Row {
            id: RowId::ForwardHeld,
            needs: &[Test::Held(FORWARD)],
            next: TO_RUNNING,
            ..NO_CHANGE
        },
        Row {
            id: RowId::UpHeld,
            needs: &[Test::Held(UP)],
            next: Next {
                aim: UP_AIM,
                ..TO_STILL
            },
            beats: &[RowId::AimUpOrAimDownHeld, RowId::BackHeld],
            ..NO_CHANGE
        },
        Row {
            id: RowId::AimUpOrAimDownHeld,
            needs: &[Test::Held(AIM)],
            next: Next {
                aim: AIM_UP_ELSE_DOWN,
                ..TO_STILL
            },
            beats: &[RowId::ForwardHeld, RowId::BackHeld],
            ..NO_CHANGE
        },
        Row {
            id: RowId::BackHeld,
            needs: &[Test::Held(BACK)],
            next: TO_TURNING,
            effects: &[Effect::TurnRound],
            beats: &[RowId::ForwardHeld],
            ..NO_CHANGE
        },
    ],
    last: Row {
        id: RowId::AnythingElse,
        next: Next {
            aim: FORWARD_AIM,
            ..KEEP_POSE
        },
        effects: &[Effect::EndSkid],
        ..NO_CHANGE
    },
};

const TO_LEAPING: Next = Next {
    action: Some(Action::Leaping),
    ..TO_STILL
};

const BACK_AND_JUMP: &[Test] = &[Test::Held(BACK), Test::Held(key::JUMP)];

static RECOILING: Situation = Situation {
    doing: Doing::Recoiling,
    moves: Moves::DropsInPlace,
    footing: Footing::OnHerFeet,
    rows: &[Row {
        id: RowId::BackAndJumpHeld,
        needs: BACK_AND_JUMP,
        next: TO_LEAPING,
        ..NO_CHANGE
    }],
    last: Row {
        id: RowId::AnythingElse,
        effects: &[Effect::EndSkid],
        ..NO_CHANGE
    },
};

static LEAPING: Situation = Situation {
    doing: Doing::StraightJump,
    moves: Moves::Leap,
    footing: Footing::OnHerFeet,
    rows: &[
        Row {
            id: RowId::BackAndJumpHeld,
            needs: BACK_AND_JUMP,
            beats_unless: Some(Beat {
                row: RowId::ForwardAndJumpHeld,
                unless: &[&[Test::Faces(Side::Left)]],
            }),
            ..NO_CHANGE
        },
        Row {
            id: RowId::ForwardAndJumpHeld,
            needs: &[Test::Held(FORWARD), Test::Held(key::JUMP)],
            next: Next {
                legs: Some(Legs::Striding),
                ..TO_JUMPING
            },
            effects: &[Effect::AlongHerFacing],
            ..NO_CHANGE
        },
        Row {
            id: RowId::JumpHeld,
            needs: &[Test::Held(key::JUMP)],
            next: TO_JUMPING,
            effects: &[Effect::AlongHerFacing],
            ..NO_CHANGE
        },
    ],
    last: Row {
        id: RowId::AnythingElse,
        next: TO_JUMPING,
        effects: &[Effect::AlongHerFacing, Effect::LeapLetGo],
        ..NO_CHANGE
    },
};
