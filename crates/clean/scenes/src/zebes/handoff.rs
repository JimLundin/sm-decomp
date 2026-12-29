use render::plane::PlanePose;

use crate::zebes::report::{EnergyRequest, LandingHandoff, LandingSiteRequest, Requests};
use crate::zebes::state::{PlacedPictures, ZebesStage, ZebesState};
use render::light::ScreenLight;

impl ZebesState {
    #[must_use]
    pub(crate) fn leave(&mut self) -> Requests {
        self.light = ScreenLight::BLACK;
        self.pose = PlanePose::CLEARED;
        self.pictures = PlacedPictures::default();
        self.stage = ZebesStage::Complete;
        Requests {
            handoff: Some(LandingHandoff {
                health: EnergyRequest::RestoreFull,
                landing_site: LandingSiteRequest::BeginLoad,
            }),
            ..Requests::NONE
        }
    }
}
