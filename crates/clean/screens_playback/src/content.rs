use core::num;

use types::playback::{PadSample, TimelineProgress};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PadHold {
    pub turns: num::NonZeroU16,
    pub sample: PadSample,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScenePad {
    pub battle: Vec<PadHold>,
    pub approach: Vec<PadHold>,
    pub watch: Vec<PadHold>,
}

pub fn sample_at(timeline: &[PadHold], progress: TimelineProgress) -> Option<PadSample> {
    let mut first_turn = TimelineProgress::START;
    for hold in timeline {
        let after = TimelineProgress(first_turn.0.checked_add(u32::from(hold.turns.get()))?);
        if progress < after {
            let sample = if progress == first_turn {
                hold.sample
            } else {
                hold.sample.held_on()
            };
            return Some(sample);
        }
        first_turn = after;
    }
    None
}
