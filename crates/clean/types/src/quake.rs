use serde::{Deserialize, Serialize};

use crate::bounded::Bounded;
use crate::bounded::bounded_quantity;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuakeDuration(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum QuakeReach {
    Whole,
    Back,
    Front,
    Scenery,
}

bounded_quantity! {
    pub struct QuakeSize(Bounded<u8, 1, 3>) as u8;
}

impl QuakeSize {
    pub const SMALL: Self = Self(Bounded::LOWEST);
    pub const LARGE: Self = Self(Bounded::HIGHEST);

    #[must_use]
    pub const fn pixels(self) -> u8 {
        self.get()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum QuakeDirection {
    Diagonal,
    Sideways,
    Vertical,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuakeKind {
    pub reach: QuakeReach,
    pub size: QuakeSize,
    pub direction: QuakeDirection,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActorShake {
    Asked,
    Unasked,
}

impl ActorShake {
    #[must_use]
    pub const fn is_asked(self) -> bool {
        matches!(self, Self::Asked)
    }
}
