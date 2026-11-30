//! The logo's fades. Spec: `LogoBrightens`, `LogoHeld` and `LogoDims` run each finished frame of
//! a fade as one frame of the shared `LightFades`; the power-on adds only the stage that runs each
//! row and the stage that follows when the fade is done.

use types::light::{FadeCount, FadeRow, Progress, ScreenLight, fade};
use types::power_on::{FinishedFrames, PowerOnStage, PowerOnState};

use crate::rules::Rules;

/// Which of the logo's fades a finished frame runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogoFade {
    /// Spec: `LogoBrightens`. The row `logo_brightens`; when done the logo is held.
    Brightens,
    /// Spec: `LogoDims`. The row `logo_dims`; when done the sound driver loads.
    Dims,
}

impl LogoFade {
    /// One finished frame of this fade from the light `from`, with the frame already counted in
    /// `frames`. The power-on's fades step every frame, so they hold no count: each runs from a
    /// count of 0 and leaves the count that comes back.
    #[must_use]
    pub const fn frame(
        self,
        rules: Rules,
        from: ScreenLight,
        frames: FinishedFrames,
    ) -> PowerOnState {
        let fading = fade(from, FadeCount::ZERO, self.row(rules));
        let stage = match fading.progress {
            Progress::Going => self.going(),
            Progress::Done => self.done(rules),
        };
        PowerOnState {
            stage,
            screen: fading.light,
            frames,
        }
    }

    /// The row of `LightFades` this fade runs.
    const fn row(self, rules: Rules) -> FadeRow {
        match self {
            Self::Brightens => rules.logo_brightens(),
            Self::Dims => rules.logo_dims(),
        }
    }

    /// The stage while the fade goes on.
    const fn going(self) -> PowerOnStage {
        match self {
            Self::Brightens => PowerOnStage::Brightening,
            Self::Dims => PowerOnStage::Dimming,
        }
    }

    /// The stage once the fade is done: held with the whole hold left, or the sound loading.
    const fn done(self, rules: Rules) -> PowerOnStage {
        match self {
            Self::Brightens => PowerOnStage::Held(rules.hold),
            Self::Dims => PowerOnStage::SoundLoading,
        }
    }
}
