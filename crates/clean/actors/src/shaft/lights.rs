use types::bounded_quantity;

use crate::passage_fade::FadeSteps;
use crate::population::rules::Rules;
use crate::population::stage::Stage;
use crate::shaft::look::AlternatingLook;

const BEACON_STEPS: u16 = 8;
const PLATFORM_FRAMES: u16 = 2;
const PLATFORM_LOOKS: u16 = 2;

bounded_quantity! {
    pub struct BeaconStep(Bounded<u16, 0, { BEACON_STEPS - 1 }>) as u16;
}

impl BeaconStep {
    #[must_use]
    pub const fn place(self) -> u16 {
        self.get()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LightsInputs {
    pub finished_frames: u16,
    pub fade_steps_taken: FadeSteps,
    pub stage: Stage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Lights {
    pub beacon: Option<BeaconStep>,
    pub platform: Option<AlternatingLook>,
}

impl Lights {
    #[must_use]
    pub fn step(inputs: LightsInputs, rules: &Rules) -> Self {
        Self {
            beacon: beacon(inputs, rules),
            platform: Some(platform(inputs.finished_frames)),
        }
    }
}

fn beacon(inputs: LightsInputs, rules: &Rules) -> Option<BeaconStep> {
    if inputs.fade_steps_taken.is_under_way() {
        None
    } else {
        BeaconStep::new(inputs.finished_frames / rules.rhythm % BEACON_STEPS)
    }
}

const fn platform(finished_frames: u16) -> AlternatingLook {
    if (finished_frames / PLATFORM_FRAMES).is_multiple_of(PLATFORM_LOOKS) {
        AlternatingLook::First
    } else {
        AlternatingLook::Second
    }
}
