use render::light::{AtEnd, Due, FadeCount, FadeRow, Levels, Pace};

use crate::fading::FadeBothWays;

#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    pub rhythm: FadeCount,
}

impl Rules {
    pub const REFERENCE: Self = Self {
        rhythm: FadeCount::ONE,
    };

    pub(crate) const fn picture_brightens(self) -> FadeRow {
        self.picture_fade().brightens()
    }

    pub(crate) const fn picture_darkens(self) -> FadeRow {
        self.picture_fade().darkens()
    }

    const fn picture_fade(self) -> FadeBothWays {
        FadeBothWays {
            step: Levels::ONE,
            pace: Pace {
                restart: self.rhythm,
                due: Due::AtZero,
            },
            at_end: AtEnd::AwaitsEndLight,
        }
    }
}
