use render::plane::PlanePose;

use crate::zebes::report::{BeginLandingSiteLoad, LandingHandoff, Requests, RestoreFullEnergy};
use crate::zebes::state::{PlacedPictures, ZebesStage, ZebesState};
use render::light::ScreenLight;

#[must_use]
pub(crate) fn leave(state: &mut ZebesState) -> Requests {
    state.light = ScreenLight::BLACK;
    state.pose = PlanePose::CLEARED;
    state.pictures = PlacedPictures::default();
    state.stage = ZebesStage::Complete;
    Requests {
        handoff: Some(LandingHandoff {
            health: RestoreFullEnergy,
            landing_site: BeginLandingSiteLoad,
        }),
        ..Requests::NONE
    }
}
