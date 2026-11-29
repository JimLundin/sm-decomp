//! Her State through the intro's turns: the cached body radius, the pose history and the
//! previous centre, and the rules that write each.

use types::playback::ScenePhase;
use types::serde::{Deserialize, Serialize};
use types::{Pose, Position, Radius};

use crate::control::Authority;

/// The body's size for each pose: imported content the caller supplies.
pub trait PoseBodies {
    /// Her body's half-width and half-height, in whole pixels, in `pose`.
    fn radius(&self, pose: Pose) -> Radius;
}

/// Spec: `RememberIntroPose`. Her last two remembered full poses, each recorded by her
/// creation, a resolved pose choice or a placement.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde")]
pub struct PoseHistory {
    /// The pose recorded last. samus-appearance's `PlacedStandingLeft` reads it, before a
    /// placement records, for her clip at that placement.
    pub last: Pose,
    /// The pose recorded before it.
    pub older: Pose,
}

impl PoseHistory {
    /// Spec: `RememberIntroPose`. Record a pose: it becomes the last, and the last becomes the
    /// older. A resolved choice and a placement record alike, even when the pose is the one
    /// already last, and a choice resolved on a locked turn records too. A turn on which her pose
    /// carries on without a choice records nothing.
    pub const fn remember(&mut self, pose: Pose) {
        self.older = self.last;
        self.last = pose;
    }
}

/// The domain's complete State, which the caller carries from one turn to the next.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde")]
pub struct IntroTurnsState {
    /// Spec: `SampleIntroBody`. Her cached body radius: her creation's, then the body
    /// content's for the pose she enters a recorded turn in.
    pub radius: Radius,
    /// Spec: `RememberIntroPose`. Her last two remembered poses.
    pub poses: PoseHistory,
    /// Spec: `RememberIntroPose`. Her centre on the frame before: where she is made, then the
    /// one each room start's placement writes. The handoff leaves it as it is.
    pub previous_centre: Position,
}

impl IntroTurnsState {
    /// Spec: `IntroSamusCreated`. A newly created Samus, made from her creation alone: her
    /// previous centre is where she is made (`centre`, fractions included), both remembered
    /// poses are the pose she is made in (`made`, samus-movement's `NewlyCreated`), and her
    /// cached body radius is the creation's. Nothing of a State she had before carries over.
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

    /// Spec: `SampleIntroBody`. As a turn enters, before its input and pose changes: under
    /// recorded control, the radius becomes the body content's for `entry_pose`, her pose at
    /// entry, and stays so through the rest of the turn; with the battle locked it carries.
    /// `phase` is the scene phase the recorded pad's step on this turn starts from.
    pub fn sample_body(&mut self, phase: ScenePhase, entry_pose: Pose, bodies: &impl PoseBodies) {
        match Authority::of(phase) {
            Authority::Recorded => self.radius = bodies.radius(entry_pose),
            Authority::Locked => {}
        }
    }

    /// Spec: `RememberIntroPose`, its room start arm. A room start places her standing left in
    /// `placed`, which the pose history records, and her previous centre becomes `previous`,
    /// the one the room's placement writes (world-intro-rooms' `PlaceSamusInIntroRoom`).
    pub const fn start_room(&mut self, placed: Pose, previous: Position) {
        self.poses.remember(placed);
        self.previous_centre = previous;
    }
}
