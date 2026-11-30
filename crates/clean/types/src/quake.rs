use core::num;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuakePhase(pub u16);

impl QuakePhase {
    #[must_use]
    pub const fn advanced(self) -> Self {
        Self(self.0.wrapping_add(1))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuakeDuration(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum QuakeReach {
    Whole,
    Back,
    Front,
    Scenery,
}

const SMALLEST_SIZE: u8 = 1;
const LARGEST_SIZE: u8 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct QuakeSize(u8);

impl QuakeSize {
    pub const LARGE: Self = Self(LARGEST_SIZE);

    #[must_use]
    pub const fn new(pixels: u8) -> Option<Self> {
        if pixels >= SMALLEST_SIZE && pixels <= LARGEST_SIZE {
            Some(Self(pixels))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn pixels(self) -> u8 {
        self.0
    }
}

impl TryFrom<u8> for QuakeSize {
    type Error = &'static str;

    fn try_from(pixels: u8) -> Result<Self, Self::Error> {
        Self::new(pixels).ok_or("a quake's size must be 1, 2 or 3 px")
    }
}

impl From<QuakeSize> for u8 {
    fn from(size: QuakeSize) -> Self {
        size.pixels()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum QuakeDirection {
    Diagonal,
    Sideways,
    UpAndDown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuakeKind {
    pub reach: QuakeReach,
    pub size: QuakeSize,
    pub direction: QuakeDirection,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QuakeRequest {
    pub kind: QuakeKind,
    pub duration: QuakeDuration,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shake {
    pub kind: QuakeKind,
    pub remaining: num::NonZeroU16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoomQuakeState {
    pub phase: QuakePhase,
    pub shake: Option<Shake>,
}

impl RoomQuakeState {
    #[must_use]
    pub const fn remaining(&self) -> QuakeDuration {
        match self.shake {
            Some(shake) => QuakeDuration(shake.remaining.get()),
            None => QuakeDuration(0),
        }
    }
}
