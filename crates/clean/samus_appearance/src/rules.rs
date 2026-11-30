use core::num::Wrapping;

use enum_map::EnumMap;
use types::{BoostStage, Fixed};

use crate::clip::ShownFrames;
use crate::state::Laps;

#[derive(Clone, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub struct Rules {
    pub breathing_threshold: u16,
    pub restart_frames: ShownFrames,
    pub fast_fall_speed: Fixed,
    pub fast_fall_frames: ShownFrames,
    pub rising_frames: ShownFrames,
    pub laps_per_stage: EnumMap<BoostStage, Laps>,
}

impl Rules {
    pub const VANILLA: Self = Self {
        breathing_threshold: 30,
        restart_frames: ShownFrames(15),
        fast_fall_speed: Wrapping(0x0005_0000),
        fast_fall_frames: ShownFrames(7),
        rising_frames: ShownFrames(3),
        laps_per_stage: EnumMap::from_array([
            Laps::ONE,
            Laps::ONE,
            Laps::ONE,
            Laps::ONE,
            Laps::TWO,
        ]),
    };
}
