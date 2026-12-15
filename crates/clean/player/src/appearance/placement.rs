use crate::pose::Pose;

use crate::appearance::clip::ClipSlowdown;
use crate::appearance::inputs::{AppearanceContent, Figure, MissingClip};
use crate::appearance::reach::StandingClip;
use crate::appearance::state::AppearanceState;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StandingPlacement {
    pub figure: Figure,
    pub remembered: Pose,
    pub start_slowdown: ClipSlowdown,
}

impl StandingPlacement {
    fn standing_clip(self) -> StandingClip {
        if self.figure.pose == self.remembered {
            StandingClip::Keeps
        } else {
            StandingClip::Starts {
                start_slowdown: self.start_slowdown,
            }
        }
    }
}

impl AppearanceState {
    pub fn place_standing(
        &mut self,
        placement: Option<StandingPlacement>,
        figure: Figure,
        content: &impl AppearanceContent,
    ) -> Result<Figure, MissingClip> {
        match placement {
            Some(placement) => self.stand(placement.figure, placement.standing_clip(), content),
            None => Ok(figure),
        }
    }
}
