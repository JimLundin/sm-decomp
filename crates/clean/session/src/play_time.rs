use serde::{Deserialize, Serialize};
use types::WholeEnergy;

use crate::modes::WorkStart;

pub use types::{PlayFrames, PlayHours, PlayMinutes, PlaySeconds, PlayTime};

#[derive(Debug)]
pub struct QualifiedOpportunity;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Clock {
    time: PlayTime,
}

impl Clock {
    #[must_use]
    pub const fn restore(time: PlayTime) -> Self {
        Self { time }
    }

    #[must_use]
    pub const fn time(&self) -> PlayTime {
        self.time
    }

    pub const fn set(&mut self, time: PlayTime) {
        self.time = time;
    }

    pub const fn advance(&mut self, _opportunity: QualifiedOpportunity) -> PlayTime {
        let mut next = self.time;
        if let Some(frames) = PlayFrames::new(next.frames.get().wrapping_add(1)) {
            next.frames = frames;
        } else if let Some(seconds) = PlaySeconds::new(next.seconds.get().wrapping_add(1)) {
            next.frames = PlayFrames::ZERO;
            next.seconds = seconds;
        } else if let Some(minutes) = PlayMinutes::new(next.minutes.get().wrapping_add(1)) {
            next.frames = PlayFrames::ZERO;
            next.seconds = PlaySeconds::ZERO;
            next.minutes = minutes;
        } else if let Some(hours) = PlayHours::new(next.hours.get().wrapping_add(1)) {
            next.frames = PlayFrames::ZERO;
            next.seconds = PlaySeconds::ZERO;
            next.minutes = PlayMinutes::ZERO;
            next.hours = hours;
        }
        self.time = next;
        self.time
    }
}

#[must_use]
pub const fn after_work(time: PlayTime, energy: WholeEnergy, work_begun: WorkStart) -> PlayTime {
    if work_begun.began() && energy.get() > 0 {
        Clock::restore(time).advance(QualifiedOpportunity)
    } else {
        time
    }
}
