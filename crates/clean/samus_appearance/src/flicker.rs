//! Body visibility at an ordinary room drawing opportunity.

use core::num;

use types::Parity;

/// The facts for one ordinary body draw, after any hit and before spending protection or push time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OrdinaryBodyDraw {
    /// Health has at least one protection frame left at the draw.
    pub protected_while_drawn: bool,
    /// Movement has at least one push frame left at the draw, regardless of pose.
    pub push_time_left: bool,
    /// A special suit colour effect has time left at the draw, separate from the hurt colour pulse.
    pub timed_special_colour: bool,
    /// Parity of finished frames at the start of ordinary gameplay work.
    pub finished_frame_parity: Parity,
}

impl OrdinaryBodyDraw {
    /// Spec: `ProtectionFlicker`. Omit all body placements on odd frames while protected,
    /// unless push time or special suit colour time remains. Body tile requests are unaffected.
    #[must_use]
    pub const fn body_drawn(self) -> bool {
        !self.protected_while_drawn
            || self.push_time_left
            || self.timed_special_colour
            || matches!(self.finished_frame_parity, Parity::Even)
    }
}

/// Push frames left, 0 to 255 (samus-movement's push).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PushTime(pub u8);

impl PushTime {
    /// Spec: `PushAtTheDraw`. The push time her drawing reads, from `self`, her push time before
    /// her moves, and `hit`, the push a hit gives her this frame, where a hit pushes her, else
    /// none: the hit's push where there is one, else `self`. A push frame is spent only after the
    /// drawing.
    #[must_use]
    pub const fn at_the_draw(self, hit: Option<num::NonZeroU8>) -> Self {
        match hit {
            Some(push) => Self(push.get()),
            None => self,
        }
    }

    /// Whether any push frame is left (`ProtectionFlicker`).
    #[must_use]
    pub const fn any_left(self) -> bool {
        self.0 > 0
    }
}

/// Protection frames left, as Health holds them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ProtectionTime(pub u16);

impl ProtectionTime {
    /// Whether any protection frame is left (`ProtectionFlicker`).
    #[must_use]
    pub const fn any_left(self) -> bool {
        self.0 > 0
    }
}
