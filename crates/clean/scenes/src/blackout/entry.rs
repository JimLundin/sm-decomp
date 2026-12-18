use render::light::{Level, ScreenLight};

use crate::blackout::state::{
    BlackoutPhase, BlackoutPicture, BlackoutState, BlackoutTimer, FinishedPasses, PreparedPicture,
    ShaftStage, StatusBarFrames, TimerActivity, TimerCentiseconds, WaitPasses, WorkPass,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ElevatorReach {
    pub hold: u8,
    pub countdown: TimerCentiseconds,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdmissionFault {
    Light,
    Hold,
}

impl ElevatorReach {
    pub const FULL_HOLD: u8 = WaitPasses::WHOLE.get();

    pub fn wait(self, light: ScreenLight) -> Result<WaitPasses, AdmissionFault> {
        if !matches!(light, ScreenLight::Lit(level) if level != Level::BLACK) {
            return Err(AdmissionFault::Light);
        }
        WaitPasses::new(self.hold)
            .filter(|wait| *wait == WaitPasses::WHOLE)
            .ok_or(AdmissionFault::Hold)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ElevatorEntry {
    pub reach: ElevatorReach,
    pub picture: PreparedPicture,
    pub light: ScreenLight,
    pub published: BlackoutPicture,
    pub finished: FinishedPasses,
    pub status_bar_frames: StatusBarFrames,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AdmissionRefused {
    pub entry: ElevatorEntry,
    pub fault: AdmissionFault,
}

impl ElevatorEntry {
    pub fn admit(self) -> Result<BlackoutState, Box<AdmissionRefused>> {
        let wait = match self.reach.wait(self.light) {
            Ok(wait) => wait,
            Err(fault) => return Err(Box::new(AdmissionRefused { entry: self, fault })),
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
