use render::light::{Level, ScreenLight};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogoHoldFrames(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FinishedFrames(pub u16);

impl FinishedFrames {
    pub const ZERO: Self = Self(0);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PowerOnStage {
    BeforeLogo,
    Brightening,
    Held(LogoHoldFrames),
    Dimming,
    SoundLoading,
    Settling,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PowerOnState {
    pub stage: PowerOnStage,
    pub screen: ScreenLight,
    pub frames: FinishedFrames,
}

impl PowerOnState {
    pub const AT_POWER_ON: Self = Self {
        stage: PowerOnStage::BeforeLogo,
        screen: ScreenLight::Blank(Level::FULL),
        frames: FinishedFrames::ZERO,
    };
}
