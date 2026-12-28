use crate::pose::{Action, Aim, Body, Gun, Legs, Pose, Sprite};
use types::{Facing, Side};

use crate::appearance::clip::{ClipSlowdown, Step};
use crate::appearance::inputs::{AppearanceContent, Figure, MissingClip, clip_of};
use crate::appearance::progress::ClipProgress;
use crate::appearance::state::Appearance;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StandingClip {
    Starts { start_slowdown: ClipSlowdown },
    Keeps,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ElevatorReach {
    pub side: Side,
    pub clip: StandingClip,
}

impl ElevatorReach {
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

impl Appearance {
    pub(crate) fn stand(
        &mut self,
        standing: Figure,
        clip: StandingClip,
        content: &impl AppearanceContent,
    ) -> Result<Figure, MissingClip> {
        if let StandingClip::Starts { start_slowdown } = clip {
            let hold = clip_of(content, standing)?.hold(Step::FIRST);
            let progress = ClipProgress::on(Step::FIRST, hold, &[start_slowdown]);
            self.animation = self.animation.with_progress(progress);
        }
        Ok(standing)
    }

    pub fn reach_elevator(
        &mut self,
        reach: Option<ElevatorReach>,
        figure: Figure,
        content: &impl AppearanceContent,
    ) -> Result<Figure, MissingClip> {
        let Some(distance) = reach else {
            return Ok(figure);
        };
        self.stand(distance.figure(), distance.clip, content)
    }
}
