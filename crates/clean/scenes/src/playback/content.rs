use core::num;

use super::state::{PadSample, ScenePhase, TimelineProgress};

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct PadHold {
    pub turns: num::NonZeroU16,
    pub sample: PadSample,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct ScenePad {
    pub(super) battle: Timeline,
    pub(super) approach: Timeline,
    pub(super) watch: Timeline,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimelineFault {
    Empty,
    PressWithoutHold,
    TooLong,
    DoesNotFinishWalking,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(transparent)]
pub(super) struct Timeline {
    holds: Vec<PadHold>,
    #[serde(skip)]
    turns: u32,
}

fn count_turns(total: u32, hold: &PadHold) -> Result<u32, TimelineFault> {
    if hold.sample.is_valid() {
        total
            .checked_add(u32::from(hold.turns.get()))
            .ok_or(TimelineFault::TooLong)
    } else {
        Err(TimelineFault::PressWithoutHold)
    }
}

fn sample_in(holds: &[PadHold], progress: TimelineProgress) -> Option<PadSample> {
    let mut first_turn = TimelineProgress::START;
    for hold in holds {
        let after = TimelineProgress(first_turn.0.strict_add(u32::from(hold.turns.get())));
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

impl Timeline {
    fn new(holds: Vec<PadHold>) -> Result<Self, TimelineFault> {
        if holds.is_empty() {
            return Err(TimelineFault::Empty);
        }
        let turns = holds.iter().try_fold(0_u32, count_turns)?;
        Ok(Self { holds, turns })
    }

    fn walking(holds: Vec<PadHold>) -> Result<Self, TimelineFault> {
        let timeline = Self::new(holds)?;
        if timeline.holds.last().map(|hold| hold.sample.held)
            == Some(PadSample::walking_left().held)
        {
            Ok(timeline)
        } else {
            Err(TimelineFault::DoesNotFinishWalking)
        }
    }

    pub(super) fn sample_at(&self, progress: TimelineProgress) -> Option<PadSample> {
        sample_in(&self.holds, progress)
    }
}

impl ScenePad {
    pub fn new(
        battle: Vec<PadHold>,
        approach: Vec<PadHold>,
        watch: Vec<PadHold>,
    ) -> Result<Self, TimelineFault> {
        Ok(Self {
            battle: Timeline::new(battle)?,
            approach: Timeline::walking(approach)?,
            watch: Timeline::walking(watch)?,
        })
    }

    #[must_use]
    pub fn accepts_phase(&self, phase: ScenePhase) -> bool {
        let (place, timeline) = match phase {
            ScenePhase::Battle(place) => (place, &self.battle),
            ScenePhase::Approach(place) => (place, &self.approach),
            ScenePhase::Watch(place) => (place, &self.watch),
            ScenePhase::Off | ScenePhase::BattleLocked | ScenePhase::Released => return true,
        };
        place.progress.0 <= timeline.turns && place.last.is_valid()
    }
}
