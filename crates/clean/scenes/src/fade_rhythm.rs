use render::light::{AtEnd, Due, FadeCount, FadeRow, Levels, Pace, Way};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    pub rhythm: FadeCount,
}

impl Rules {
    pub const REFERENCE: Self = Self {
        rhythm: FadeCount::ONE,
    };

    pub(crate) const fn picture_brightens(self) -> FadeRow {
        FadeRow {
            way: Way::Brighten,
            ..self.picture_darkens()
        }
    }

    pub(crate) const fn picture_darkens(self) -> FadeRow {
        FadeRow {
            way: Way::Darken,
            step: Levels::ONE,
            pace: Pace {
                restart: self.rhythm,
                due: Due::AtZero,
            },
            at_end: AtEnd::AwaitsEndLight,
        }
    }
}
