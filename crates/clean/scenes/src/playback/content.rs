use core::num;

use types::playback::{PadSample, ScenePhase, TimelineProgress};

#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct PadHold {
    pub turns: num::NonZeroU16,
    pub sample: PadSample,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct ScenePad {
    pub battle: Vec<PadHold>,
    pub approach: Vec<PadHold>,
    pub watch: Vec<PadHold>,
}

impl ScenePad {
    #[must_use]
    pub fn accepts_phase(&self, phase: ScenePhase) -> bool {
        let (place, timeline) = match phase {
            ScenePhase::Battle(place) => (place, &self.battle),
            ScenePhase::Approach(place) => (place, &self.approach),
            ScenePhase::Watch(place) => (place, &self.watch),
            ScenePhase::Off | ScenePhase::BattleLocked | ScenePhase::Released => return true,
        };
        let turns = timeline.iter().try_fold(0_u32, |total, hold| {
            total.checked_add(u32::from(hold.turns.get()))
        });
        turns.iter().any(|&turns| place.progress.0 <= turns)
            && place
                .last
                .pressed
                .iter()
                .all(|(action, pressed)| !*pressed || place.last.held[action])
    }
}

pub fn sample_at(timeline: &[PadHold], progress: TimelineProgress) -> Option<PadSample> {
    let mut first_turn = TimelineProgress::START;
    for hold in timeline {
        let after = TimelineProgress(first_turn.0.checked_add(u32::from(hold.turns.get()))?);
        if progress == first_turn {
            return Some(hold.sample);
        }
        if progress < after {
            return Some(hold.sample.held_on());
        }
        first_turn = after;
    }
    None
}
