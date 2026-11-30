use types::plane::PlanePose;
use types::zebes::{Brightness, PlacedPictures, ZebesStage, ZebesState};

use crate::report::{BeginLandingSiteLoad, Handoff, Requests, RestoreFullEnergy};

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
