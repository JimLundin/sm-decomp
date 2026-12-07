use render::light::{FadeCount, FadeRow, Progress, ScreenLight, fade};

use crate::boot::rules::Rules;
use crate::boot::state::{FinishedFrames, PowerOnStage, PowerOnState};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogoFade {
    Brightens,
    Dims,
}

impl LogoFade {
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

    const fn row(self, rules: Rules) -> FadeRow {
        match self {
            Self::Brightens => rules.logo_brightens(),
            Self::Dims => rules.logo_dims(),
        }
    }

    const fn going(self) -> PowerOnStage {
        match self {
            Self::Brightens => PowerOnStage::Brightening,
            Self::Dims => PowerOnStage::Dimming,
        }
    }

    const fn done(self, rules: Rules) -> PowerOnStage {
        match self {
            Self::Brightens => PowerOnStage::Held(rules.hold),
            Self::Dims => PowerOnStage::SoundLoading,
        }
    }
}
