use render::light::{Level, ScreenLight};

use crate::blackout::state::{
    BlackoutPhase, BlackoutPicture, BlackoutState, BlackoutTimer, PreparedPicture, ShaftStage,
    TimerActivity, TimerCentiseconds, WaitPasses, WorkPass,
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
        if matches!(light, ScreenLight::Lit(level) if level != Level::BLACK) {
            WaitPasses::new(self.hold)
                .filter(|wait| *wait == WaitPasses::WHOLE)
                .ok_or(AdmissionFault::Hold)
        } else {
            Err(AdmissionFault::Light)
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ElevatorEntry {
    pub reach: ElevatorReach,
    pub picture: PreparedPicture,
    pub light: ScreenLight,
    pub published: BlackoutPicture,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AdmissionRefused {
    pub entry: ElevatorEntry,
    pub fault: AdmissionFault,
}

impl ElevatorEntry {
    pub fn admit(self) -> Result<BlackoutState, Box<AdmissionRefused>> {
        match self.reach.wait(self.light) {
            Ok(wait) => Ok(BlackoutState {
                phase: BlackoutPhase::Hold(wait),
                light: self.light,
                published: self.published,
                pass: WorkPass::Prepared(self.picture),
                timer: BlackoutTimer {
                    time: self.reach.countdown,
                    activity: TimerActivity::Active,
                },
                shaft: ShaftStage::Rotating,
            }),
            Err(fault) => Err(Box::new(AdmissionRefused { entry: self, fault })),
        }
    }
}
