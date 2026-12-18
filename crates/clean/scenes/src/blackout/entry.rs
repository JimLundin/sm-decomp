use actors::ceres::ElevatorLock;
use render::light::{Level, ScreenLight};

use crate::blackout::state::{
    BlackoutPhase, BlackoutPicture, BlackoutState, BlackoutTimer, FinishedPasses, PreparedPicture,
    ShaftStage, StatusBarFrames, TimerActivity, TimerCentiseconds, WaitPasses, WorkPass,
};

/// The reach an ordinary room pass reports: the shaft's lock and the countdown that pass drew.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ElevatorReach {
    pub lock: ElevatorLock,
    pub countdown: TimerCentiseconds,
}

impl ElevatorReach {
    /// `AdmitElevatorWork`: the wait starts only from the shaft's full hold, on a lit screen.
    #[must_use]
    pub fn wait(self, light: ScreenLight) -> Option<WaitPasses> {
        let lit = matches!(light, ScreenLight::Lit(level) if level != Level::BLACK);
        WaitPasses::new(self.lock.hold).filter(|wait| lit && *wait == WaitPasses::WHOLE)
    }
}

/// The completed ordinary room pass that reached the elevator, and what play carried into it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ElevatorEntry {
    pub reach: ElevatorReach,
    pub picture: PreparedPicture,
    pub light: ScreenLight,
    pub published: BlackoutPicture,
    pub finished: FinishedPasses,
    pub status_bar_frames: StatusBarFrames,
}

impl ElevatorEntry {
    /// `AdmitElevatorWork`: the scene starts holding her, with the reach pass's picture still
    /// unpublished. A refused entry comes back whole.
    ///
    /// # Errors
    ///
    /// Returns the entry when its hold is not the full hold or its light is not lit.
    pub fn admit(self) -> Result<BlackoutState, Box<Self>> {
        let Some(wait) = self.reach.wait(self.light) else {
            return Err(Box::new(self));
        };
        Ok(BlackoutState {
            phase: BlackoutPhase::Hold(wait),
            light: self.light,
            published: self.published,
            pass: WorkPass::Prepared(self.picture),
            timer: BlackoutTimer {
                time: self.reach.countdown,
                activity: TimerActivity::Active,
            },
            shaft: ShaftStage::Rotating,
            finished: self.finished,
            status_bar_frames: self.status_bar_frames,
        })
    }
}
