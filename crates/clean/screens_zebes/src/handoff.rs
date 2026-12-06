use types::plane::PlanePose;

use crate::report::{BeginLandingSiteLoad, Handoff, Requests, RestoreFullEnergy};
use crate::state::{PlacedPictures, ZebesStage, ZebesState};
use types::light::ScreenLight;

#[must_use]
pub fn leave(state: &mut ZebesState) -> Requests {
    state.light = ScreenLight::BLACK;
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
