//! Standing her still from outside her own pose choice: the elevator's reach, after her own
//! frame and before her drawing, and the one place that starts her standing clip or keeps it,
//! which a placement in the intro shares.

use types::{Action, Aim, Body, Facing, Gun, Legs, Pose, Side, Sprite};

use crate::clip::{Slowdown, Step};
use crate::inputs::{AppearanceContent, Figure, MissingClip, clip_of};
use crate::state::{AppearanceState, Playhead};

/// Spec: `ElevatorReachStance`, `PlacedStandingLeft`. What standing her still does to her
/// standing clip: the reach and a placement make the same choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StandingClip {
    /// It starts her standing clip: on step 0, with its step-0 hold plus the start slowdown the
    /// liquids work out for the standing pose as the time left, not run down by the event.
    Starts {
        /// The start slowdown for the standing pose.
        start_slowdown: Slowdown,
    },
    /// It keeps her clip as it was: her step and the time left stay as they are.
    Keeps,
}

/// Spec: `ElevatorReachStance`. The elevator's reach this frame (boss-ceres-ridley's reach).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ElevatorReach {
    /// The side she is to face.
    pub side: Side,
    /// Whether it starts her standing clip or keeps it.
    pub clip: StandingClip,
}

impl ElevatorReach {
    /// Spec: `ElevatorReachStance`. Her figure at the reach: upright and still, facing its side,
    /// aimed forward, gun stowed, legs together, in the plain sprite.
    #[must_use]
    pub const fn figure(self) -> Figure {
        let facing = match self.side {
            Side::Left => Facing::Left,
            Side::Right => Facing::Right,
        };
        Figure {
            pose: Pose {
                body: Body::Upright,
                action: Action::Still,
                facing,
                aim: Aim::Forward,
                gun: Gun::Stowed,
                legs: Legs::Together,
            },
            sprite: Sprite::Plain,
        }
    }
}

impl AppearanceState {
    /// Spec: `ElevatorReachStance`, `PlacedStandingLeft`. Stands her in `standing`, her clip
    /// started or kept as `clip` says.
    ///
    /// # Errors
    ///
    /// `MissingClip` with `standing`, where `clip` starts it and `content` holds no clip for it;
    /// the State is then left as it was.
    pub(crate) fn stand(
        &mut self,
        standing: Figure,
        clip: StandingClip,
        content: &impl AppearanceContent,
    ) -> Result<Figure, MissingClip> {
        if let StandingClip::Starts { start_slowdown } = clip {
            let hold = clip_of(content, standing)?.hold(Step::FIRST);
            self.animation.playhead = Playhead::on(Step::FIRST, hold, &[start_slowdown]);
        }
        Ok(standing)
    }

    /// Spec: `ElevatorReachStance`. After her own frame and before her drawing, a reach stands
    /// her as [`ElevatorReach::figure`] gives, her standing clip started or kept as the reach
    /// says. No reach changes nothing. Gives the figure she is drawn in: the reach's, else
    /// `figure`, the one her frame left her in.
    ///
    /// # Errors
    ///
    /// `MissingClip` with the standing figure, where a reach starts her standing clip and
    /// `content` holds no clip for it; the State is then left as it was.
    pub fn reach_elevator(
        &mut self,
        reach: Option<ElevatorReach>,
        figure: Figure,
        content: &impl AppearanceContent,
    ) -> Result<Figure, MissingClip> {
        reach.map_or(Ok(figure), |reach| {
            self.stand(reach.figure(), reach.clip, content)
        })
    }
}
