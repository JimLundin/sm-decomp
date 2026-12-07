use render::light::{AtEnd, FadeRow, Levels, Pace, Way};

use crate::boot::state::LogoHoldFrames;

const REFERENCE_HOLD: LogoHoldFrames = LogoHoldFrames(120);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
        FadeRow {
            way: Way::Brighten,
            step: self.fade_step,
            pace: Pace::EVERY_FRAME,
            at_end: AtEnd::Settles,
        }
    }

    #[must_use]
    pub const fn logo_dims(self) -> FadeRow {
        FadeRow {
            way: Way::Darken,
            step: self.fade_step,
            pace: Pace::EVERY_FRAME,
            at_end: AtEnd::Settles,
        }
    }
}
