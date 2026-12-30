use render::ColourBand;
use render::colour_effects::ColourEffect;
use types::program::StepIndex;

use crate::passage_fade::FadeSteps;
use crate::population::rules::Rules;
use crate::population::stage::Stage;
use crate::shaft::look::AlternatingLook;

const PLATFORM_FRAMES: u16 = 2;
const PLATFORM_LOOKS: u16 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LightsInputs<'a> {
    pub beacon: &'a ColourEffect<ColourBand>,
    pub finished_frames: u16,
    pub fade_steps_taken: FadeSteps,
    pub stage: Stage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Lights {
    pub beacon: Option<StepIndex>,
    pub platform: Option<AlternatingLook>,
}

impl Lights {
    #[must_use]
    pub fn step(inputs: LightsInputs<'_>, rules: &Rules) -> Self {
        Self {
            beacon: beacon(inputs, rules),
            platform: Some(platform(inputs.finished_frames)),
        }
    }
}

fn beacon(inputs: LightsInputs<'_>, rules: &Rules) -> Option<StepIndex> {
    if inputs.fade_steps_taken.is_under_way() {
        None
    } else {
        inputs
            .beacon
            .at_elapsed(inputs.finished_frames / rules.rhythm)
    }
}

const fn platform(finished_frames: u16) -> AlternatingLook {
    if (finished_frames / PLATFORM_FRAMES).is_multiple_of(PLATFORM_LOOKS) {
        AlternatingLook::First
    } else {
        AlternatingLook::Second
    }
}
