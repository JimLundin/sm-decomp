use render::light::{Level, ScreenLight};
use serde::{Deserialize, Serialize};
use types::program::{Cursor, StepIndex};

use crate::timeline::before;

pub const BEFORE_LOGO: Cursor = before(StepIndex(0));
pub const BRIGHTENING: Cursor = before(StepIndex(1));
pub(super) const LOGO_HOLD: StepIndex = StepIndex(2);
pub const DIMMING: Cursor = before(StepIndex(3));
pub const SOUND_LOADING: Cursor = before(StepIndex(4));
pub const SETTLING: Cursor = before(StepIndex(5));

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogoHoldFrames(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FinishedFrames(pub u16);

impl FinishedFrames {
    pub const ZERO: Self = Self(0);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PowerOnState {
    pub position: Cursor,
    pub screen: ScreenLight,
    pub frames: FinishedFrames,
}

impl PowerOnState {
    pub const AT_POWER_ON: Self = Self {
        position: BEFORE_LOGO,
        screen: ScreenLight::Blank(Level::FULL),
        frames: FinishedFrames::ZERO,
    };
}
