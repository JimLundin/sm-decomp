use types::{Parity, PushFrames};

use crate::health::ProtectionFrames;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OrdinaryBodyDraw {
    pub protection_while_drawn: ProtectionFrames,
    pub push_time: PushFrames,
    pub timed_special_colour: bool,
    pub finished_frame_parity: Parity,
}

impl OrdinaryBodyDraw {
    #[must_use]
    pub fn body_drawn(self) -> bool {
        self.protection_while_drawn == ProtectionFrames::ZERO
            || self.push_time != PushFrames::NONE
            || self.timed_special_colour
            || matches!(self.finished_frame_parity, Parity::Even)
    }
}

#[must_use]
pub fn push_at_the_draw(before_her_moves: PushFrames, hit: Option<PushFrames>) -> PushFrames {
    hit.filter(|push| *push != PushFrames::NONE)
        .unwrap_or(before_her_moves)
}
