use crate::pose::Pose;
use types::playback::ScenePhase;
use types::serde::{Deserialize, Serialize};
use types::{Position, Radius};

use crate::intro_turns::control::Authority;

pub trait PoseBodies {
    fn radius(&self, pose: Pose) -> Radius;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde")]
pub struct PoseHistory {
    pub last: Pose,
    pub older: Pose,
}

impl PoseHistory {
    pub const fn remember(&mut self, pose: Pose) {
        self.older = self.last;
        self.last = pose;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde")]
pub struct IntroTurnsState {
    pub radius: Radius,
    pub poses: PoseHistory,
    pub previous_centre: Position,
}

impl IntroTurnsState {
    #[must_use]
    pub const fn created(centre: Position, made: Pose, radius: Radius) -> Self {
        Self {
            radius,
            poses: PoseHistory {
                last: made,
                older: made,
            },
            previous_centre: centre,
        }
    }

    pub fn sample_body(&mut self, phase: ScenePhase, entry_pose: Pose, bodies: &impl PoseBodies) {
        match Authority::of(phase) {
            Authority::Recorded => self.radius = bodies.radius(entry_pose),
            Authority::Locked => {}
        }
    }

    pub const fn start_room(&mut self, placed: Pose, previous: Position) {
        self.poses.remember(placed);
        self.previous_centre = previous;
    }
}
