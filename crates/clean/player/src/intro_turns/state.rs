use crate::pose::Pose;
use types::playback::ScenePhase;
use types::serde::{Deserialize, Serialize};
use types::{Position, Radius};

use crate::intro_turns::control::{Authority, ControlTurn};

/// The imported body content: a pose's radii, or none when the content has no body for it.
pub trait PoseBodies {
    fn radius(&self, pose: Pose) -> Option<Radius>;
}

/// The entry pose has no body content, so an unlocked turn stops there (`SampleIntroBody`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MissingBody {
    pub pose: Pose,
}

/// Her last two remembered poses. Only a resolved choice or an explicit placement writes them
/// (`RememberIntroPose`).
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
    /// `IntroSamusCreated`: nothing of an earlier State carries over.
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

    /// The turn's entry, decided once from the phase it begins in (`FinishIntroControlTurn`):
    /// an unlocked turn samples the entry pose's body before any placement or choice
    /// (`SampleIntroBody`), and a locked one carries the radius it sampled before.
    ///
    /// # Errors
    ///
    /// An unlocked turn whose entry pose has no body content stops with that pose, keeping the
    /// cached radius.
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

    /// The pose chooser resolved a pose, perhaps the one she has. A pose carried on without a
    /// choice, or a proposal left pending, is `None` and keeps both remembered poses.
    pub const fn resolve_choice(&mut self, resolved: Option<Pose>) {
        if let Some(pose) = resolved {
            self.poses.remember(pose);
        }
    }

    /// The handoff places her: the placement is remembered and her previous centre stays.
    pub const fn place_at_handoff(&mut self, placed: Pose) {
        self.poses.remember(placed);
    }

    /// A room start places her and writes the previous centre the room's placement decides.
    pub const fn start_room(&mut self, placed: Pose, previous: Position) {
        self.poses.remember(placed);
        self.previous_centre = previous;
    }
}
