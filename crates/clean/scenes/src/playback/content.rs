use core::{num, ops::ControlFlow};

use super::state::{PadSample, ScenePhase, TimelinePlace, TimelineProgress};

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
}

fn count_turns(
    TimelineProgress(total): TimelineProgress,
    hold: &PadHold,
) -> Result<TimelineProgress, TimelineFault> {
    if hold.sample.is_valid() {
        total
            .checked_add(u32::from(hold.turns.get()))
            .map(TimelineProgress)
            .ok_or(TimelineFault::TooLong)
    } else {
        Err(TimelineFault::PressWithoutHold)
    }
}

fn add_turns(TimelineProgress(total): TimelineProgress, hold: &PadHold) -> TimelineProgress {
    TimelineProgress(total.strict_add(u32::from(hold.turns.get())))
}

impl PadHold {
    fn sample_at(
        &self,
        first: TimelineProgress,
        progress: TimelineProgress,
    ) -> ControlFlow<PadSample, TimelineProgress> {
        let TimelineProgress(first_turn) = first;
        let after = TimelineProgress(first_turn.strict_add(u32::from(self.turns.get())));
        if progress == first {
            ControlFlow::Break(self.sample)
        } else {
            self.held_sample(progress, after)
        }
    }

    fn held_sample(
        &self,
        progress: TimelineProgress,
        after: TimelineProgress,
    ) -> ControlFlow<PadSample, TimelineProgress> {
        if progress < after {
            ControlFlow::Break(self.sample.held_on())
        } else {
            ControlFlow::Continue(after)
        }
    }
}

fn sample_in(holds: &[PadHold], progress: TimelineProgress) -> Option<PadSample> {
    let sample = |first, row: &PadHold| row.sample_at(first, progress);
    holds
        .iter()
        .try_fold(TimelineProgress::START, sample)
        .break_value()
}

impl Timeline {
    fn new(holds: Vec<PadHold>) -> Result<Self, TimelineFault> {
        if holds.is_empty() {
            Err(TimelineFault::Empty)
        } else {
            let _ = holds
                .iter()
                .try_fold(TimelineProgress::START, count_turns)?;
            Ok(Self { holds })
        }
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

    fn can_resume_at(&self, place: TimelinePlace) -> bool {
        place.progress <= self.end() && place.last.is_valid()
    }

    fn end(&self) -> TimelineProgress {
        self.holds.iter().fold(TimelineProgress::START, add_turns)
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
    pub fn can_accept_phase(&self, phase: ScenePhase) -> bool {
        match phase {
            ScenePhase::Battle(place) => self.battle.can_resume_at(place),
            ScenePhase::Approach(place) => self.approach.can_resume_at(place),
            ScenePhase::Watch(place) => self.watch.can_resume_at(place),
            ScenePhase::Off | ScenePhase::BattleLocked | ScenePhase::Released => true,
        }
    }
}
