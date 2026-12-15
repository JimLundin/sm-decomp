use types::program::Frames;

const SPACE_HOLD_FRAMES: u16 = 192;
const PLANET_HOLD_FRAMES: u16 = 64;

#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    pub hold_frames: Frames,
}

impl Rules {
    pub const SPACE_REFERENCE: Self = Self {
        hold_frames: Frames::of::<SPACE_HOLD_FRAMES>(),
    };
    pub const PLANET_REFERENCE: Self = Self {
        hold_frames: Frames::of::<PLANET_HOLD_FRAMES>(),
    };
}
