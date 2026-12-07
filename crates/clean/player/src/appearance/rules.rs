use core::num::Wrapping;

use enum_map::EnumMap;
use types::{BoostStage, Fixed};

use crate::appearance::clip::ShownFrames;
use crate::appearance::state::Laps;

const RESTART_COUNT: u16 = 15;
const RESTART_FRAMES: ShownFrames = ShownFrames::constant::<RESTART_COUNT>();
const FAST_FALL_COUNT: u16 = 7;
const FAST_FALL_FRAMES: ShownFrames = ShownFrames::constant::<FAST_FALL_COUNT>();
const RISING_COUNT: u16 = 3;
const RISING_FRAMES: ShownFrames = ShownFrames::constant::<RISING_COUNT>();

#[derive(Clone, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub struct AppearanceRules {
    pub breathing_threshold: u16,
    pub restart_frames: ShownFrames,
    pub fast_fall_speed: Fixed,
    pub fast_fall_frames: ShownFrames,
    pub rising_frames: ShownFrames,
    pub laps_per_stage: EnumMap<BoostStage, Laps>,
}

impl AppearanceRules {
    pub const VANILLA: Self = Self {
        breathing_threshold: 30,
        restart_frames: RESTART_FRAMES,
        fast_fall_speed: Wrapping(0x0005_0000),
        fast_fall_frames: FAST_FALL_FRAMES,
        rising_frames: RISING_FRAMES,
        laps_per_stage: EnumMap::from_array([
            Laps::ONE,
            Laps::ONE,
            Laps::ONE,
            Laps::ONE,
            Laps::TWO,
        ]),
    };
}
