//! The elevator's reach: it stands her still facing its side, after her own frame and before
//! her drawing.

use types::{Action, Aim, Body, Facing, Gun, Legs, Pose, Side, Sprite};

use crate::clip::{Slowdown, Step};
use crate::inputs::{AppearanceContent, Figure, MissingClip, clip_of};
use crate::state::{AppearanceState, Playhead};

/// Spec: `ElevatorReachStance`. What the reach does to her standing clip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StandingClip {
    /// It starts her standing clip, slowed by the start slowdown the liquids work out for the
    /// standing pose.
    Starts {
        /// The start slowdown for the standing pose.
        start_slowdown: Slowdown,
    },
    /// It keeps her standing clip as it was.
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
    /// Spec: `ElevatorReachStance`. After her own frame and before her drawing, a reach stands
    /// her as [`ElevatorReach::figure`] gives; one that starts her standing clip puts it on step
    /// 0 with its step-0 hold plus the start slowdown as the time left, not run down this
    /// frame, and one that keeps it leaves her step and time left as they are. No reach changes
    /// nothing. Gives the figure she is drawn in: the reach's, else `figure`, the one her frame
    /// left her in.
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
        let Some(reach) = reach else {
            return Ok(figure);
        };
        let standing = reach.figure();
        if let StandingClip::Starts { start_slowdown } = reach.clip {
            let clip = clip_of(content, standing)?;
            self.animation.playhead =
                Playhead::on(Step::FIRST, clip.hold(Step::FIRST), &[start_slowdown]);
        }
        Ok(standing)
    }
}
