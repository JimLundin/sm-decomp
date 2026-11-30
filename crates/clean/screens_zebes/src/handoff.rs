use types::plane::PlanePose;

use crate::report::{BeginLandingSiteLoad, Handoff, Requests, RestoreFullEnergy};
use crate::state::{Brightness, PlacedPictures, ZebesStage, ZebesState};

#[must_use]
pub fn leave(state: &mut ZebesState) -> Requests {
    state.light = Brightness::Blanked;
    state.pose = PlanePose::CLEARED;
    state.pictures = PlacedPictures::default();
    state.stage = ZebesStage::Complete;
    Requests {
        handoff: Some(Handoff {
            health: RestoreFullEnergy,
            landing_site: BeginLandingSiteLoad,
        }),
        ..Requests::NONE
    }
}
