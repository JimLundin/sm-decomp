//! The lights, one piece of the shaft as she arrives, which the shaft's overlay shows: the
//! beacon pulsing through its colour sets and the platform below turning. They remember
//! nothing: each follows from the count of finished frames on the frame it is shown.
//!
//! Outside the escape, the caller steps them ([`Lights::step`]) on each overlay turn. In the
//! escape, the overlay grants light turns on its first turn and once hidden. Without a light
//! turn the screen keeps what it shows.

use crate::fade_steps::FadeSteps;
use crate::look::AlternatingLook;
use crate::rules::Rules;
use crate::station::Stage;

/// `BeaconCycles`: the beacon's cycle has eight colour sets.
const BEACON_STEPS: u16 = 8;
/// `PlatformTurns`: the platform shows each of its looks for two frames.
const PLATFORM_FRAMES: u16 = 2;
/// `PlatformTurns`: the platform has two looks.
const PLATFORM_LOOKS: u16 = 2;

/// The beacon's step: its place in its cycle of eight colour sets, 0 to 7. The colours of each
/// set are the shaft's content; showing them is the renderer's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BeaconStep(u16);

impl BeaconStep {
    /// The step at this place in the cycle, or none past its last.
    #[must_use]
    pub const fn new(place: u16) -> Option<Self> {
        if place < BEACON_STEPS {
            Some(Self(place))
        } else {
            None
        }
    }

    /// Its place in the cycle.
    #[must_use]
    pub const fn place(self) -> u16 {
        self.0
    }
}

/// What a step of the lights reads, on a frame the shaft's overlay runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LightsInputs {
    /// The count of finished frames: the frames the game has finished, as the last frame left
    /// it, wrapping at 16 bits. It never starts again, unlike the HUD's frame count.
    pub finished_frames: u16,
    /// The fade's steps taken (`FadeStepsTaken`).
    pub fade_steps_taken: FadeSteps,
    /// The station's stage.
    pub stage: Stage,
}

/// What a step of the lights shows. Each none leaves the screen as it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lights {
    /// `BeaconCycles`: the beacon's step, whose colour set the screen's colours take.
    pub beacon: Option<BeaconStep>,
    /// `PlatformTurns`: the platform's look, which of its two pictures the planes show.
    pub platform: Option<AlternatingLook>,
}

impl Lights {
    /// Spec: `BeaconCycles`, `PlatformTurns`. Step the lights on a turn granted by the
    /// overlay, regardless of stage. In the escape the overlay pauses these turns while rumbling.
    #[must_use]
    pub fn step(inputs: LightsInputs, rules: &Rules) -> Self {
        Self {
            beacon: beacon(inputs, rules),
            platform: Some(platform(inputs.finished_frames)),
        }
    }
}

/// `BeaconCycles`: the beacon shows step `(count / r) mod 8` of its cycle, one step every `r`
/// frames; none once a door's fade has taken a step, which leaves the colours as the fade
/// makes them.
fn beacon(inputs: LightsInputs, rules: &Rules) -> Option<BeaconStep> {
    (!inputs.fade_steps_taken.under_way())
        .then(|| BeaconStep(inputs.finished_frames / rules.rhythm % BEACON_STEPS))
}

/// `PlatformTurns`: the platform shows its two looks in turn, two frames each, by
/// `(count / 2) mod 2`, while a door's fade is under way too.
const fn platform(finished_frames: u16) -> AlternatingLook {
    if (finished_frames / PLATFORM_FRAMES).is_multiple_of(PLATFORM_LOOKS) {
        AlternatingLook::First
    } else {
        AlternatingLook::Second
    }
}
