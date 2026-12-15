use crate::pose::{Action, Aim, Gun, Legs, Pose, Sprite};
use types::{Body, Facing, Side};

use crate::appearance::clip::{ClipSlowdown, Step};
use crate::appearance::inputs::{AppearanceContent, Figure, MissingClip, clip_of};
use crate::appearance::state::{AppearanceState, Playhead};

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

impl AppearanceState {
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

    pub fn reach_elevator(
        &mut self,
        reach: Option<ElevatorReach>,
        figure: Figure,
        content: &impl AppearanceContent,
    ) -> Result<Figure, MissingClip> {
        match reach {
            Some(reach) => self.stand(reach.figure(), reach.clip, content),
            None => Ok(figure),
        }
    }
}
