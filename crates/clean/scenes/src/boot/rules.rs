use render::light::{FadeRow, Levels};

use crate::boot::state::LogoHoldFrames;
use crate::fading::FadeBothWays;

const REFERENCE_HOLD: LogoHoldFrames = LogoHoldFrames(120);

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Rules {
    pub fade_step: Levels,
    pub hold: LogoHoldFrames,
}

impl Rules {
    pub const REFERENCE: Self = Self {
        fade_step: Levels::ONE,
        hold: REFERENCE_HOLD,
    };

    #[must_use]
    pub const fn logo_brightens(self) -> FadeRow {
        FadeBothWays::every_frame(self.fade_step).brightens()
    }

    #[must_use]
    pub const fn logo_dims(self) -> FadeRow {
        FadeBothWays::every_frame(self.fade_step).darkens()
    }
}
