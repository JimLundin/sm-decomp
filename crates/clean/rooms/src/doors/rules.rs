use core::num::Wrapping;

use enum_map::{Enum, EnumMap};
use types::{Fixed, Heading, Px};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, serde::Serialize)]
pub enum Axis {
    Across,
    DownUp,
}

impl Axis {
    #[must_use]
    pub const fn of(way: Heading) -> Self {
        if way.is_vertical() {
            Self::DownUp
        } else {
            Self::Across
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Rules {
    pub fade_steps: u8,
    pub slide_step: Px,
    pub slide_length: EnumMap<Axis, u16>,
    pub carry_speed: EnumMap<Axis, Fixed>,
}

const FADE_STEPS: u8 = 12;
const SLIDE_STEP: Px = Wrapping(4);
const SLIDE_ACROSS: u16 = 64;
const SLIDE_DOWN_UP: u16 = 57;
const SPEED_ACROSS: Fixed = Wrapping(0x0000_C800);
const SPEED_DOWN_UP: Fixed = Wrapping(0x0001_8000);

impl Default for Rules {
    fn default() -> Self {
        Self {
            fade_steps: FADE_STEPS,
            slide_step: SLIDE_STEP,
            slide_length: EnumMap::from_fn(slide_length),
            carry_speed: EnumMap::from_fn(carry_speed),
        }
    }
}

const fn slide_length(axis: Axis) -> u16 {
    match axis {
        Axis::Across => SLIDE_ACROSS,
        Axis::DownUp => SLIDE_DOWN_UP,
    }
}

const fn carry_speed(axis: Axis) -> Fixed {
    match axis {
        Axis::Across => SPEED_ACROSS,
        Axis::DownUp => SPEED_DOWN_UP,
    }
}
