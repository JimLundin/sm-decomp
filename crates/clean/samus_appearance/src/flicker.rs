use core::num;

use types::Parity;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OrdinaryBodyDraw {
    pub protected_while_drawn: bool,
    pub push_time_left: bool,
    pub timed_special_colour: bool,
    pub finished_frame_parity: Parity,
}

impl OrdinaryBodyDraw {
    #[must_use]
    pub const fn body_drawn(self) -> bool {
        !self.protected_while_drawn
            || self.push_time_left
            || self.timed_special_colour
            || matches!(self.finished_frame_parity, Parity::Even)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PushTime(pub u8);

impl PushTime {
    #[must_use]
    pub const fn at_the_draw(self, hit: Option<num::NonZeroU8>) -> Self {
        match hit {
            Some(push) => Self(push.get()),
            None => self,
        }
    }

    #[must_use]
    pub const fn any_left(self) -> bool {
        self.0 > 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ProtectionTime(pub u16);

impl ProtectionTime {
    #[must_use]
    pub const fn any_left(self) -> bool {
        self.0 > 0
    }
}
