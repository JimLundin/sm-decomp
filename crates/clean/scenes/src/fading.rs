use render::light::{AtEnd, FadeRow, Levels, Pace, Way};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FadeBothWays {
    pub step: Levels,
    pub pace: Pace,
    pub at_end: AtEnd,
}

impl FadeBothWays {
    pub(crate) const fn every_frame(step: Levels) -> Self {
        Self {
            step,
            pace: Pace::EVERY_FRAME,
            at_end: AtEnd::Settles,
        }
    }

    pub(crate) const fn brightens(self) -> FadeRow {
        self.toward(Way::Brighten)
    }

    pub(crate) const fn darkens(self) -> FadeRow {
        self.toward(Way::Darken)
    }

    const fn toward(self, way: Way) -> FadeRow {
        FadeRow {
            way,
            step: self.step,
            pace: self.pace,
            at_end: self.at_end,
        }
    }
}
