//! The power-on sequence's State: its stage, the screen and the count of finished frames.
//!
//! The game carries it from one frame end to the next, from the console's power-on until the
//! title begins, and may save and restore it.

use serde::{Deserialize, Serialize};

use crate::light::{Level, ScreenLight};

/// Whole finished frames of the logo's hold still to show (spec: `LogoHeld`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HoldFrames(pub u16);

/// The count of finished frames since power-on, or since the game began to settle: 16 bits,
/// wrapping from 65,535 to 0 (spec: `FramesCounted`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FinishedFrames(pub u16);

impl FinishedFrames {
    /// No frame finished yet.
    pub const ZERO: Self = Self(0);
}

/// Where the power-on sequence stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PowerOnStage {
    /// Black, before the logo's first frame finishes.
    BeforeLogo,
    /// The logo brightening.
    Brightening,
    /// The logo held at full, with the frames of the hold left.
    Held(HoldFrames),
    /// The logo dimming.
    Dimming,
    /// Black while the sound driver loads.
    SoundLoading,
    /// Black while the game settles, before the title.
    Settling,
}

/// The power-on sequence's complete State. A caller may set any stage, screen and count, read
/// them back, carry them forward and restore them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PowerOnState {
    /// Where the sequence stands.
    pub stage: PowerOnStage,
    /// The screen at the last frame end.
    pub screen: ScreenLight,
    /// The count of finished frames.
    pub frames: FinishedFrames,
}

impl PowerOnState {
    /// The State at the console's power-on: before the logo, blank at full level, no frame
    /// finished.
    pub const AT_POWER_ON: Self = Self {
        stage: PowerOnStage::BeforeLogo,
        screen: ScreenLight::Blank(Level::FULL),
        frames: FinishedFrames::ZERO,
    };
}
