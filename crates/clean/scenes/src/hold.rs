use core::num;

use types::bounded::Bounded;
use types::bounded_quantity;

const LONGEST_HOLD: u16 = u16::MAX;
const SPACE_HOLD_FRAMES: u16 = 192;
const PLANET_HOLD_FRAMES: u16 = 64;

bounded_quantity! {
    pub struct HoldFrames(Bounded<num::NonZeroU16, 1, LONGEST_HOLD>) as u16;
}

impl HoldFrames {
    #[must_use]
    pub const fn counted_down(self) -> Option<Self> {
        Self::admitted(self.0.predecessor())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    pub hold_frames: HoldFrames,
}

impl Rules {
    pub const SPACE_REFERENCE: Self = Self {
        hold_frames: HoldFrames(Bounded::constant::<SPACE_HOLD_FRAMES>()),
    };
    pub const PLANET_REFERENCE: Self = Self {
        hold_frames: HoldFrames(Bounded::constant::<PLANET_HOLD_FRAMES>()),
    };
}
