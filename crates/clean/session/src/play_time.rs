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
        let time = self.time;
        self.time = if let Some(frames) = PlayFrames::new(time.frames.get().wrapping_add(1)) {
            PlayTime { frames, ..time }
        } else if let Some(seconds) = PlaySeconds::new(time.seconds.get().wrapping_add(1)) {
            PlayTime {
                frames: PlayFrames::ZERO,
                seconds,
                ..time
            }
        } else if let Some(minutes) = PlayMinutes::new(time.minutes.get().wrapping_add(1)) {
            PlayTime {
                frames: PlayFrames::ZERO,
                seconds: PlaySeconds::ZERO,
                minutes,
                ..time
            }
        } else if let Some(hours) = PlayHours::new(time.hours.get().wrapping_add(1)) {
            PlayTime {
                frames: PlayFrames::ZERO,
                seconds: PlaySeconds::ZERO,
                minutes: PlayMinutes::ZERO,
                hours,
            }
        } else {
            time
        };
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
