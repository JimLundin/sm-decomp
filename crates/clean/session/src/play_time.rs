use serde::{Deserialize, Serialize};
use types::WholeEnergy;

use crate::modes::WorkStart;

pub use types::{PlayFrames, PlayHours, PlayMinutes, PlaySeconds, PlayTime};

#[derive(Debug)]
pub enum PlayOpportunity {
    Qualified,
}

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

    pub const fn advance(&mut self, _opportunity: PlayOpportunity) -> PlayTime {
        self.time = self.time.next_frame();
        self.time
    }
}

#[must_use]
pub const fn after_work(time: PlayTime, energy: WholeEnergy, work_begun: WorkStart) -> PlayTime {
    if work_begun.has_begun() && energy.get() > 0 {
        Clock::restore(time).advance(PlayOpportunity::Qualified)
    } else {
        time
    }
}
