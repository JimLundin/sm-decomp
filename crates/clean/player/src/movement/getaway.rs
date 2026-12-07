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
        num::Wrapping(magnitude.0 >> self.get().min(Self::MAX_APPLIED))
    }
}

pub fn displacement(speed: Fixed, side: Side, carry: Fixed, limit: Px) -> Fixed {
    let signed = if side == Side::Left { -speed } else { speed } + carry;
    let limit = limit.0.min(i16::MAX.cast_unsigned()).cast_signed();
    let whole = signed
        .pixel()
        .0
        .cast_signed()
        .clamp(limit.wrapping_neg(), limit);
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
            *pending = None;
        }
    }

    pub fn discard_pose<C>(self, deferred: &mut Option<(Pose, C)>) {
        if self == Self::Clear
            || self == Self::DiscardBackwardLeap
                && deferred
                    .as_ref()
                    .is_some_and(|(pose, _)| pose.action == Action::Leaping)
        {
            *deferred = None;
        }
    }
}

#[cfg(test)]
mod tests;
