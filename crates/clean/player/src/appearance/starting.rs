use crate::pose::{Action, Aim, Pose};
use types::{Body, LandedFrom};

use crate::appearance::clip::{Clip, ClipSlowdown, Step};
use crate::appearance::inputs::{Figure, Inputs, MoveEvent};
use crate::appearance::state::Playhead;

enum Actions {
    Any,
    OneOf(&'static [Action]),
    AnyButATurn,
}

struct Poses {
    body: Option<Body>,
    actions: Actions,
    aim: Option<Aim>,
}

impl Poses {
    fn names(&self, pose: Pose) -> bool {
        let action = match self.actions {
            Actions::Any => true,
            Actions::OneOf(actions) => actions.contains(&pose.action),
            Actions::AnyButATurn => !matches!(pose.action, Action::Turning(_)),
        };
        action
            && (self.body.is_none() || self.body == Some(pose.body))
            && (self.aim.is_none() || self.aim == Some(pose.aim))
    }
}

#[derive(Clone, Copy)]
enum Start {
    Kept,
    At(Step),
}

struct Row {
    takes: Poses,
    from: Poses,
    starts: Start,
}

const BALL_GOES_ON: &[Action] = &[Action::Still, Action::Rolling, Action::Falling];

const RUNNING: Poses = Poses {
    body: None,
    actions: Actions::OneOf(&[Action::Running]),
    aim: None,
};

const BALL: Poses = Poses {
    body: Some(Body::Ball),
    actions: Actions::OneOf(BALL_GOES_ON),
    aim: None,
};

const SPRING_BALL: Poses = Poses {
    body: Some(Body::SpringBall),
    actions: Actions::Any,
    aim: None,
};

const TABLE: [Row; 7] = [
    Row {
        takes: RUNNING,
        from: RUNNING,
        starts: Start::Kept,
    },
    Row {
        takes: BALL,
        from: BALL,
        starts: Start::Kept,
    },
    Row {
        takes: SPRING_BALL,
        from: SPRING_BALL,
        starts: Start::Kept,
    },
    Row {
        takes: Poses {
            body: None,
            actions: Actions::OneOf(&[Action::Spinning]),
            aim: None,
        },
        from: Poses {
            body: None,
            actions: Actions::OneOf(&[Action::Spinning, Action::WallJumping]),
            aim: None,
        },
        starts: Start::At(Step::SECOND),
    },
    Row {
        takes: Poses {
            body: Some(Body::Upright),
            actions: Actions::OneOf(&[
                Action::Still,
                Action::Landing(LandedFrom::Jump),
                Action::Landing(LandedFrom::Spin),
            ]),
            aim: Some(Aim::Up),
        },
        from: Poses {
            body: None,
            actions: Actions::AnyButATurn,
            aim: Some(Aim::Up),
        },
        starts: Start::At(Step::SECOND),
    },
    Row {
        takes: Poses {
            body: None,
            actions: Actions::OneOf(&[Action::Jumping]),
            aim: Some(Aim::Up),
        },
        from: Poses {
            body: None,
            actions: Actions::OneOf(&[Action::TakingOff]),
            aim: Some(Aim::Up),
        },
        starts: Start::At(Step::SECOND),
    },
    Row {
        takes: Poses {
            body: Some(Body::Crouched),
            actions: Actions::OneOf(&[Action::Still]),
            aim: Some(Aim::Up),
        },
        from: Poses {
            body: None,
            actions: Actions::OneOf(&[Action::Crouching]),
            aim: Some(Aim::Up),
        },
        starts: Start::At(Step::SECOND),
    },
];

#[must_use]
pub fn start(played: Playhead, from: Figure, inputs: &Inputs, clip_after: &Clip) -> Playhead {
    let takes = &inputs.figure_after;
    if from == *takes {
        return played;
    }
    let Start::At(step) = start_of(from.pose, takes.pose) else {
        return played;
    };
    let slowdowns = [inputs.liquid.start_slowdown, hand_over_slowdown(inputs)];
    Playhead::on(step, clip_after.hold(step), &slowdowns)
}

fn start_of(from: Pose, takes: Pose) -> Start {
    let Some(row) = TABLE
        .iter()
        .find(|row| row.takes.names(takes) && row.from.names(from))
    else {
        return Start::At(Step::FIRST);
    };
    row.starts
}

fn hand_over_slowdown(inputs: &Inputs) -> ClipSlowdown {
    if inputs.moves[MoveEvent::HandedOver] {
        inputs.liquid.step_slowdown
    } else {
        ClipSlowdown::NONE
    }
}
