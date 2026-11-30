use types::light::{AtEnd, FadeRow, FromBlank, Levels, Pace, Way};
use types::power_on::HoldFrames;

const REFERENCE_HOLD: HoldFrames = HoldFrames(120);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    pub fade_step: Levels,
    pub hold: HoldFrames,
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
            from_blank: FromBlank::AtItsLevel,
            at_end: AtEnd::Settles,
        }
    }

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
