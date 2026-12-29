use crate::pose::{Action, Pose};
use core::num;
use types::bounded::Bounded;
use types::{Fixed, Parts, Px, Side, fixed};

const DOWNWARD_SPEED: Fixed = num::Wrapping(0x0005_0000);

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Getaway {
    Idle,
    Pending,
    Travelling(Side),
}

impl Getaway {
    #[must_use]
    pub const fn downward_speed(self) -> Option<Fixed> {
        match self {
            Self::Travelling(_) => Some(DOWNWARD_SPEED),
            Self::Idle | Self::Pending => None,
        }
    }
}

const MOST_HALVINGS: u16 = 5;

types::bounded_quantity! {
    pub struct GetawaySlowdown(Bounded<u8, 0, MOST_HALVINGS>) as u8;
}

impl GetawaySlowdown {
    pub const NONE: Self = Self(Bounded::LOWEST);
    const MAX_APPLIED: u8 = 4;

    pub(crate) fn reduce(self, magnitude: Fixed) -> Fixed {
        magnitude >> usize::from(self.get().min(Self::MAX_APPLIED))
    }
}

pub(crate) fn displacement(
    speed: Fixed,
    side: Side,
    carry: Fixed,
    num::Wrapping(limit): Px,
) -> Fixed {
    let signed = if side == Side::Left { -speed } else { speed } + carry;
    let signed_limit = limit.min(i16::MAX.cast_unsigned()).cast_signed();
    let num::Wrapping(pixel) = signed.pixel();
    let whole = pixel
        .cast_signed()
        .clamp(signed_limit.wrapping_neg(), signed_limit);
    fixed(num::Wrapping(whole.cast_unsigned()), signed.sub())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum DeferredMotion {
    Keep,
    Clear,
    DiscardBackwardLeap,
}

impl DeferredMotion {
    pub fn discard_blast_lift<B>(self, pending: &mut Option<B>) {
        if self == Self::Clear {
            let _ = pending.take();
        }
    }

    pub fn discard_pose(self, deferred: &mut Option<Pose>) {
        if self == Self::Clear
            || self == Self::DiscardBackwardLeap
                && matches!(deferred, Some(pose) if pose.action == Action::Leaping)
        {
            let _ = deferred.take();
        }
    }
}

#[cfg(test)]
mod tests;
