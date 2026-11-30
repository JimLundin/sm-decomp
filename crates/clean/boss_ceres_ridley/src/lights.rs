use crate::fade_steps::FadeSteps;
use crate::look::AlternatingLook;
use crate::rules::Rules;
use crate::station::Stage;

const BEACON_STEPS: u16 = 8;
const PLATFORM_FRAMES: u16 = 2;
const PLATFORM_LOOKS: u16 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BeaconStep(u16);

impl BeaconStep {
    #[must_use]
    pub const fn new(place: u16) -> Option<Self> {
        if place < BEACON_STEPS {
            Some(Self(place))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn place(self) -> u16 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LightsInputs {
    pub finished_frames: u16,
    pub fade_steps_taken: FadeSteps,
    pub stage: Stage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
    (!inputs.fade_steps_taken.under_way())
        .then(|| BeaconStep(inputs.finished_frames / rules.rhythm % BEACON_STEPS))
}

const fn platform(finished_frames: u16) -> AlternatingLook {
    if (finished_frames / PLATFORM_FRAMES).is_multiple_of(PLATFORM_LOOKS) {
        AlternatingLook::First
    } else {
        AlternatingLook::Second
    }
}
