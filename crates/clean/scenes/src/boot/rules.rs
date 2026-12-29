use render::light::{FadeRow, Levels, ScreenLight};
use types::program::{Cursor, Frames};

use crate::boot::state::{
    BEFORE_LOGO, BRIGHTENING, DIMMING, LOGO_HOLD, LogoHoldFrames, SETTLING, SOUND_LOADING,
};
use crate::fading::FadeBothWays;
use crate::timeline::TimelineHold;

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

    #[must_use]
    pub const fn logo_hold_at(self, LogoHoldFrames(left): LogoHoldFrames) -> Option<Cursor> {
        self.logo_hold().at(LOGO_HOLD, left)
    }

    #[must_use]
    pub const fn logo_hold_left(self, position: Cursor) -> Option<LogoHoldFrames> {
        match self.logo_hold().remaining(LOGO_HOLD, position) {
            Some(left) => Some(LogoHoldFrames(left)),
            None => None,
        }
    }

    #[must_use]
    pub const fn can_admit_position(self, position: Cursor) -> bool {
        matches!(
            position,
            BEFORE_LOGO | BRIGHTENING | DIMMING | SOUND_LOADING | SETTLING
        ) || self.logo_hold_left(position).is_some()
    }

    pub(super) const fn logo_hold(self) -> TimelineHold {
        let LogoHoldFrames(hold) = self.hold;
        TimelineHold {
            light: ScreenLight::FULL,
            frames: Frames::new(hold),
        }
    }
}
