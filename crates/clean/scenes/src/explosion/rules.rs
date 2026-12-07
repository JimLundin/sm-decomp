use core::num;

use crate::explosion::state::HoldFrames;

const REFERENCE_HOLD_FRAMES: u16 = 192;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    pub hold_frames: HoldFrames,
}

impl Rules {
    pub const REFERENCE: Self = Self {
        hold_frames: HoldFrames(match num::NonZeroU16::new(REFERENCE_HOLD_FRAMES) {
            Some(frames) => frames,
            None => num::NonZeroU16::MIN,
        }),
    };
}
