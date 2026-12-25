use enum_map::{Enum, EnumMap};
use serde::{Deserialize, Serialize};
use types::Screen;

use crate::inputs::FrameCount;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Enum, Serialize, Deserialize)]
pub enum Boss {
    Kraid,
    Draygon,
    Crocomire,
    Phantoon,
    MotherBrain,
    RidleyInNorfair,
    RidleyInCeres,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Alternation {
    pub frames_each_way: u8,
}

impl Alternation {
    #[must_use]
    pub fn first_half(self, frame: FrameCount) -> bool {
        let each_way = u16::from(self.frames_each_way);
        matches!(
            u16::from(frame.0).checked_rem(each_way.saturating_add(each_way)),
            Some(phase) if phase < each_way
        )
    }
}

const FLASH_PHASE_FRAMES: u8 = 16;

const SAMUS_BLINK_FRAMES: u8 = 8;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rules {
    pub one_shot_flash: Alternation,
    pub her_blink: Alternation,
    pub boss_screens: EnumMap<Boss, Vec<Screen>>,
}

impl Rules {
    #[must_use]
    pub fn reference() -> Self {
        Self {
            one_shot_flash: Alternation {
                frames_each_way: FLASH_PHASE_FRAMES,
            },
            her_blink: Alternation {
                frames_each_way: SAMUS_BLINK_FRAMES,
            },
            boss_screens: EnumMap::from_fn(|boss| {
                let rows: &[Screen] = match boss {
                    Boss::Kraid | Boss::Draygon => &[
                        Screen { x: 0, y: 0 },
                        Screen { x: 1, y: 0 },
                        Screen { x: 0, y: 1 },
                        Screen { x: 1, y: 1 },
                    ],
                    Boss::Crocomire => &[
                        Screen { x: 3, y: 0 },
                        Screen { x: 4, y: 0 },
                        Screen { x: 5, y: 0 },
                    ],
                    Boss::Phantoon => &[Screen { x: 0, y: 0 }],
                    Boss::MotherBrain => &[
                        Screen { x: 0, y: 0 },
                        Screen { x: 1, y: 0 },
                        Screen { x: 2, y: 0 },
                        Screen { x: 3, y: 0 },
                    ],
                    Boss::RidleyInNorfair => &[Screen { x: 0, y: 0 }, Screen { x: 0, y: 1 }],
                    Boss::RidleyInCeres => &[],
                };
                rows.to_vec()
            }),
        }
    }
}
