use types::zebes::{Brightness, PixelPoint, PlacedPictures, PlanePose, ZebesStage, ZebesState};

use crate::report::{BeginLandingSiteLoad, Handoff, Requests, RestoreFullEnergy};

const CLEARED_POSE: PlanePose = PlanePose::new(0, 0, PixelPoint { x: 0, y: 0 });

#[must_use]
pub fn leave(state: &mut ZebesState) -> Requests {
    state.light = Brightness::Blanked;
    state.pose = CLEARED_POSE;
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
