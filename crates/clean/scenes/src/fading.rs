use render::light::{AtEnd, FadeCount, FadeRow, Levels, Pace, Progress, ScreenLight, Way, fade};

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

pub(crate) const fn fades_without_count(light: &mut ScreenLight, row: FadeRow) -> Progress {
    let faded = fade(*light, FadeCount::ZERO, row);
    *light = faded.light;
    faded.progress
}

pub(crate) const fn fades(
    light: &mut ScreenLight,
    count: &mut FadeCount,
    row: FadeRow,
) -> Progress {
    let faded = fade(*light, *count, row);
    *light = faded.light;
    *count = faded.count;
    faded.progress
}
