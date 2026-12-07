use crate::zebes::state::HoldFrames;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    pub hold_frames: HoldFrames,
}

impl Rules {
    pub const REFERENCE: Self = Self {
        hold_frames: HoldFrames::REFERENCE,
    };
}
