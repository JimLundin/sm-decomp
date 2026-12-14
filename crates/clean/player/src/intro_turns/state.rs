use crate::pose::Pose;
use types::playback::ScenePhase;
use types::serde::{Deserialize, Serialize};
use types::{Position, Radius};

use crate::intro_turns::control::{Authority, ControlTurn};

pub trait PoseBodies {
    fn radius(&self, pose: Pose) -> Option<Radius>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MissingBody {
    pub pose: Pose,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde")]
pub struct PoseHistory {
    pub last: Pose,
    pub older: Pose,
}

impl PoseHistory {
    const fn remember(&mut self, pose: Pose) {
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

    pub fn enter_turn(
        &mut self,
        phase: ScenePhase,
        entry_pose: Pose,
        bodies: &impl PoseBodies,
    ) -> Result<ControlTurn, MissingBody> {
        let authority = Authority::of(phase);
        if authority == Authority::Recorded {
            self.radius = bodies
                .radius(entry_pose)
                .ok_or(MissingBody { pose: entry_pose })?;
        }
        Ok(ControlTurn::under(authority))
    }

    pub const fn resolve_choice(&mut self, resolved: Option<Pose>) {
        if let Some(pose) = resolved {
            self.poses.remember(pose);
        }
    }

    pub const fn place_at_handoff(&mut self, placed: Pose) {
        self.poses.remember(placed);
    }

    pub const fn start_room(&mut self, placed: Pose, previous: Position) {
        self.poses.remember(placed);
        self.previous_centre = previous;
    }
}
