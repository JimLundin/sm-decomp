//! Spec: `PlacedStandingLeft`. In the intro, each intro room's start and the battle's handoff
//! to the scene stand her still facing left. Her standing clip starts again only when that pose
//! is not the pose she last took; when it is, her clip carries on where it was.

use types::Pose;

use crate::clip::Slowdown;
use crate::inputs::{AppearanceContent, Figure, MissingClip};
use crate::reach::StandingClip;
use crate::state::AppearanceState;

/// Spec: `PlacedStandingLeft`. A placement standing her still facing left in the intro: a room
/// start or the handoff, with what it reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StandingPlacement {
    /// The placed figure, the placer's: upright and still facing left, aimed forward, gun
    /// stowed, legs together, in the plain sprite. She is drawn in it from then on.
    pub figure: Figure,
    /// Her last remembered pose: the newer of samus-intro-turns' pose history as the placement
    /// finds it, before the placement records itself there.
    pub remembered: Pose,
    /// The start slowdown the liquids work out for the placed pose (0 in the intro's rooms).
    pub start_slowdown: Slowdown,
}

impl StandingPlacement {
    /// Spec: `PlacedStandingLeft`. Her clip starts when the placed pose differs from her last
    /// remembered pose, and keeps when it is that pose, whatever figure she is drawn in.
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
    /// Spec: `PlacedStandingLeft`. A placement stands her in its figure, her clip started on
    /// step 0 with the placed pose's step-0 hold plus the start slowdown as the time left, not
    /// run down by the placement, or kept as it was, as the placed pose
    /// differs from her last remembered pose or is it.
    /// Nothing else of her State changes, and no placement changes nothing. Gives the figure
    /// she is drawn in: the placed one, else `figure`, the one she was in.
    ///
    /// # Errors
    ///
    /// `MissingClip` with the placed figure, where her clip starts and `content` holds no clip
    /// for it; the State is then left as it was.
    pub fn place_standing(
        &mut self,
        placement: Option<StandingPlacement>,
        figure: Figure,
        content: &impl AppearanceContent,
    ) -> Result<Figure, MissingClip> {
        placement.map_or(Ok(figure), |placement| {
            self.stand(placement.figure, placement.standing_clip(), content)
        })
    }
}
