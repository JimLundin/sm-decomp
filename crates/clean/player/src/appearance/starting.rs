use crate::pose::{Action, Aim, Body, LandedFrom, Part, Pose, PoseSet, Turn};

use crate::appearance::clip::{Clip, ClipSlowdown, Step};
use crate::appearance::inputs::{Figure, Inputs, MoveEvent};
use crate::appearance::progress::ClipProgress;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Start {
    Kept,
    At(Step),
}

impl Start {
    pub(crate) const fn step(self) -> Option<Step> {
        match self {
            Self::At(step) => Some(step),
            Self::Kept => None,
        }
    }
}

struct Row {
    takes: PoseSet,
    from: PoseSet,
    starts: Start,
}

const UP: Part<Aim> = Part::OneOf(&[Aim::Up]);

const RUNNING: PoseSet = PoseSet::doing(Part::Any, &[Action::Running]);

const BALL: PoseSet = PoseSet::doing(
    Part::OneOf(&[Body::Ball]),
    &[Action::Still, Action::Rolling, Action::Falling],
);

const SPRING_BALL: PoseSet = PoseSet {
    body: Part::OneOf(&[Body::SpringBall]),
    ..PoseSet::ANY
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
        takes: PoseSet::doing(Part::Any, &[Action::Spinning]),
        from: PoseSet::doing(Part::Any, &[Action::Spinning, Action::WallJumping]),
        starts: Start::At(Step::SECOND),
    },
    Row {
        takes: PoseSet {
            aim: UP,
            ..PoseSet::doing(
                Part::OneOf(&[Body::Upright]),
                &[
                    Action::Still,
                    Action::Landing(LandedFrom::Jump),
                    Action::Landing(LandedFrom::Spin),
                ],
            )
        },
        from: PoseSet {
            action: Part::AnyBut(&[
                Action::Turning(Turn::Fall),
                Action::Turning(Turn::Ground),
                Action::Turning(Turn::Jump),
                Action::Turning(Turn::MoonwalkJump),
            ]),
            aim: UP,
            ..PoseSet::ANY
        },
        starts: Start::At(Step::SECOND),
    },
    Row {
        takes: PoseSet {
            aim: UP,
            ..PoseSet::doing(Part::Any, &[Action::Jumping])
        },
        from: PoseSet {
            aim: UP,
            ..PoseSet::doing(Part::Any, &[Action::TakingOff])
        },
        starts: Start::At(Step::SECOND),
    },
    Row {
        takes: PoseSet {
            aim: UP,
            ..PoseSet::doing(Part::OneOf(&[Body::Crouched]), &[Action::Still])
        },
        from: PoseSet {
            aim: UP,
            ..PoseSet::doing(Part::Any, &[Action::Crouching])
        },
        starts: Start::At(Step::SECOND),
    },
];

#[must_use]
pub(crate) fn start(
    played: ClipProgress,
    from: Figure,
    inputs: &Inputs,
    clip_after: &Clip,
) -> ClipProgress {
    let takes = inputs.figure_after;
    if from == takes {
        played
    } else {
        let Start::At(step) = start_of(from.pose, takes.pose) else {
            return played;
        };
        let slowdowns = [inputs.liquid.start_slowdown, hand_over_slowdown(inputs)];
        ClipProgress::on(step, clip_after.hold(step), &slowdowns)
    }
}

fn start_of(from: Pose, takes: Pose) -> Start {
    let Some(row) = rows_for(takes).find(|row| row.from.has_pose(from)) else {
        return Start::At(Step::FIRST);
    };
    row.starts
}

pub(crate) fn possible_starts(pose: Pose) -> impl Iterator<Item = Start> {
    rows_for(pose).map(|row| row.starts)
}

fn rows_for(pose: Pose) -> impl Iterator<Item = &'static Row> {
    TABLE.iter().filter(move |row| row.takes.has_pose(pose))
}

fn hand_over_slowdown(inputs: &Inputs) -> ClipSlowdown {
    if inputs.moves.contains(MoveEvent::HandedOver) {
        inputs.liquid.step_slowdown
    } else {
        ClipSlowdown::NONE
    }
}

#[cfg(test)]
mod tests;
