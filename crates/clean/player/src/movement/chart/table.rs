use crate::movement::rows::{
    DOWN_TO_FORWARD, Doing, Effect, Met, NO_CHANGE, Next, NextFacing, Row, RowId, TO_FALLING,
    TO_JUMPING, TO_SPINNING, TO_STILL, Test, UP_AIM,
};
use crate::pose::{Action, Aim, Body, Gun, LandedFrom, Legs, Turn};
use types::Item;
use types::button::SHOOT;

const SPRING_BALL: Test = Test::With(&[Item::SpringBall]);

pub(crate) const MOVES_MET: &[Row] = &[
    Row {
        id: RowId::WallStopAimedUp,
        needs: &[
            Test::Met(Met::Wall),
            Test::Doing(&[Doing::Running]),
            Test::Aimed(&[Aim::Up]),
        ],
        next: Next {
            aim: UP_AIM,
            ..TO_STILL
        },
        ..NO_CHANGE
    },
    Row {
        id: RowId::WallStop,
        needs: &[Test::Met(Met::Wall), Test::Doing(&[Doing::Running])],
        next: Next {
            action: Some(Action::AgainstWall),
            aim: DOWN_TO_FORWARD,
            ..TO_STILL
        },
        ..NO_CHANGE
    },
    Row {
        id: RowId::WallKick,
        needs: &[Test::Met(Met::WallKick), Test::Doing(&[Doing::Spinning])],
        next: Next {
            action: Some(Action::WallJumping),
            ..TO_STILL
        },
        ..NO_CHANGE
    },
    Row {
        id: RowId::FloorFromALeap,
        needs: &[Test::Met(Met::Floor), Test::Action(&[Action::Leaping])],
        next: Next {
            action: Some(Action::Landing(LandedFrom::Jump)),
            facing: NextFacing::Back,
            ..TO_STILL
        },
        ..NO_CHANGE
    },
    Row {
        id: RowId::FloorFiring,
        needs: &[
            Test::Met(Met::Floor),
            Test::Doing(&[Doing::StraightJump, Doing::Falling, Doing::Recoiling]),
            Test::Aimed(&[Aim::Forward]),
            Test::Held(SHOOT),
        ],
        next: Next {
            action: Some(Action::Landing(LandedFrom::Jump)),
            gun: Some(Gun::Drawn),
            ..TO_STILL
        },
        ..NO_CHANGE
    },
    Row {
        id: RowId::FloorFromAJump,
        needs: &[
            Test::Met(Met::Floor),
            Test::Doing(&[Doing::StraightJump, Doing::Falling, Doing::Recoiling]),
        ],
        next: Next {
            action: Some(Action::Landing(LandedFrom::Jump)),
            aim: DOWN_TO_FORWARD,
            ..TO_STILL
        },
        ..NO_CHANGE
    },
    Row {
        id: RowId::FloorFromASpin,
        needs: &[
            Test::Met(Met::Floor),
            Test::Doing(&[Doing::Spinning, Doing::WallJumping]),
        ],
        next: Next {
            action: Some(Action::Landing(LandedFrom::Spin)),
            ..TO_STILL
        },
        ..NO_CHANGE
    },
    Row {
        id: RowId::FloorBouncing,
        needs: &[
            Test::Met(Met::Floor),
            Test::Doing(&[Doing::Ball, Doing::Hop]),
            Test::Airborne,
        ],
        ..NO_CHANGE
    },
    Row {
        id: RowId::FloorComingToRest,
        needs: &[
            Test::Met(Met::Floor),
            Test::Doing(&[Doing::Ball, Doing::Hop]),
        ],
        next: Next {
            body: None,
            ..TO_STILL
        },
        ..NO_CHANGE
    },
    Row {
        id: RowId::NoFloorUprightOrCrouched,
        needs: &[
            Test::Met(Met::NoFloor),
            Test::Body(&[Body::Upright, Body::Crouched]),
        ],
        next: TO_FALLING,
        ..NO_CHANGE
    },
    Row {
        id: RowId::NoFloorBall,
        needs: &[
            Test::Met(Met::NoFloor),
            Test::Body(&[Body::Ball, Body::SpringBall]),
        ],
        next: Next {
            body: None,
            ..TO_FALLING
        },
        ..NO_CHANGE
    },
    Row {
        id: RowId::Ceiling,
        needs: &[Test::Met(Met::Ceiling)],
        ..NO_CHANGE
    },
];

pub(crate) const STEP_BLOCKED: Next = Next {
    action: Some(Action::AgainstWall),
    aim: &[],
    ..TO_STILL
};

pub(crate) const ANIMATION_ENDS: &[Row] = &[
    Row {
        id: RowId::TakingOffEnds,
        needs: &[Test::Action(&[Action::TakingOff])],
        next: Next {
            aim: &[],
            ..TO_JUMPING
        },
        ..NO_CHANGE
    },
    Row {
        id: RowId::CrouchedTurnEnds,
        needs: &[
            Test::Body(&[Body::Crouched]),
            Test::Action(&[Action::Turning(Turn::Ground)]),
        ],
        next: Next {
            body: Some(Body::Crouched),
            aim: &[],
            ..TO_STILL
        },
        effects: &[Effect::LoseDash],
        ..NO_CHANGE
    },
    Row {
        id: RowId::GroundTurnEnds,
        needs: &[Test::Action(&[Action::Turning(Turn::Ground)])],
        next: Next {
            aim: &[],
            ..TO_STILL
        },
        effects: &[Effect::LoseDash],
        ..NO_CHANGE
    },
    Row {
        id: RowId::JumpTurnEndsAimedForward,
        needs: &[
            Test::Action(&[Action::Turning(Turn::Jump)]),
            Test::Aimed(&[Aim::Forward]),
        ],
        next: Next {
            legs: Some(Legs::Striding),
            ..TO_JUMPING
        },
        effects: &[Effect::LoseDash],
        ..NO_CHANGE
    },
    Row {
        id: RowId::JumpTurnEnds,
        needs: &[Test::Action(&[Action::Turning(Turn::Jump)])],
        next: Next {
            aim: &[],
            ..TO_JUMPING
        },
        effects: &[Effect::LoseDash],
        ..NO_CHANGE
    },
    Row {
        id: RowId::FallTurnEnds,
        needs: &[Test::Action(&[Action::Turning(Turn::Fall)])],
        next: Next {
            aim: &[],
            ..TO_FALLING
        },
        effects: &[Effect::LoseDash],
        ..NO_CHANGE
    },
    Row {
        id: RowId::MoonwalkJumpTurnEnds,
        needs: &[Test::Action(&[Action::Turning(Turn::MoonwalkJump)])],
        next: TO_SPINNING,
        effects: &[Effect::Moonfall],
        ..NO_CHANGE
    },
    Row {
        id: RowId::CrouchingEnds,
        needs: &[Test::Action(&[Action::Crouching])],
        next: Next {
            body: Some(Body::Crouched),
            aim: &[],
            ..TO_STILL
        },
        ..NO_CHANGE
    },
    Row {
        id: RowId::StandingUpEnds,
        needs: &[Test::Action(&[Action::StandingUp])],
        next: Next {
            aim: &[],
            ..TO_STILL
        },
        ..NO_CHANGE
    },
    Row {
        id: RowId::MorphingEndsSpringBallInTheAir,
        needs: &[
            Test::Action(&[Action::Morphing]),
            SPRING_BALL,
            Test::Airborne,
        ],
        next: Next {
            body: Some(Body::SpringBall),
            ..TO_FALLING
        },
        ..NO_CHANGE
    },
    Row {
        id: RowId::MorphingEndsSpringBall,
        needs: &[Test::Action(&[Action::Morphing]), SPRING_BALL],
        next: Next {
            body: Some(Body::SpringBall),
            ..TO_STILL
        },
        ..NO_CHANGE
    },
    Row {
        id: RowId::MorphingEndsInTheAir,
        needs: &[Test::Action(&[Action::Morphing]), Test::Airborne],
        next: Next {
            body: Some(Body::Ball),
            ..TO_FALLING
        },
        ..NO_CHANGE
    },
    Row {
        id: RowId::MorphingEnds,
        needs: &[Test::Action(&[Action::Morphing])],
        next: Next {
            body: Some(Body::Ball),
            ..TO_STILL
        },
        ..NO_CHANGE
    },
    Row {
        id: RowId::LandingEnds,
        needs: &[Test::Action(&[
            Action::Landing(LandedFrom::Jump),
            Action::Landing(LandedFrom::Spin),
        ])],
        next: Next {
            aim: &[],
            ..TO_STILL
        },
        ..NO_CHANGE
    },
    Row {
        id: RowId::UnmorphingEnds,
        needs: &[Test::Action(&[Action::Unmorphing])],
        next: Next {
            body: Some(Body::Crouched),
            ..TO_STILL
        },
        effects: &[Effect::ComesToTheGround],
        ..NO_CHANGE
    },
];
