//! The numbers an adjusted game may change, the logo's fade step and its hold, and the logo's two
//! fades as rows of `LightFades`.

use types::light::{AtEnd, FadeRow, FromBlank, Levels, Pace, Way};
use types::power_on::HoldFrames;

/// Spec: `LogoHeld`. The reference hold: 120 finished frames.
const REFERENCE_HOLD: HoldFrames = HoldFrames(120);

/// The power-on's adjustable numbers. `REFERENCE` is the game as it ships; any other value is an
/// adjusted game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    /// Spec: `LogoBrightens`, `LogoDims`. The levels per finished frame of both fades, 1 to 15.
    pub fade_step: Levels,
    /// Spec: `LogoHeld`. The finished frames the logo stays at full before it dims.
    pub hold: HoldFrames,
}

impl Rules {
    /// The reference rules: a fade step of 1 and a hold of 120 frames.
    pub const REFERENCE: Self = Self {
        fade_step: Levels::ONE,
        hold: REFERENCE_HOLD,
    };

    /// Spec: `LogoBrightens`. The row `logo_brightens`: brightening by the fade step, a step
    /// every frame, a blank screen read at its level, settling at full.
    #[must_use]
    pub const fn logo_brightens(self) -> FadeRow {
        FadeRow {
            way: Way::Brighten,
            step: self.fade_step,
            pace: Pace::EVERY_FRAME,
            from_blank: FromBlank::AtItsLevel,
            at_end: AtEnd::Settles,
        }
    }

    /// Spec: `LogoDims`. The row `logo_dims`: darkening by the fade step, a step every frame, a
    /// blank screen read at its level, settling at black.
    #[must_use]
    pub const fn logo_dims(self) -> FadeRow {
        FadeRow {
            way: Way::Darken,
            step: self.fade_step,
            pace: Pace::EVERY_FRAME,
            from_blank: FromBlank::AtItsLevel,
            at_end: AtEnd::Settles,
        }
    }
}
