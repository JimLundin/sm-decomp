//! A whole-energy count: the whole part of her energy, a hit's worth, a capacity.

use serde::{Deserialize, Serialize};

/// The largest whole-energy count.
const MOST_WHOLE_ENERGY: u16 = 32767;

/// A whole-energy count, `0..=32767`: Health's unit for her whole energy and for the whole
/// energy its inputs name (a hit's worth, a refill's capacity, a start's energy).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "u16", into = "u16")]
pub struct WholeEnergy(u16);

impl WholeEnergy {
    /// No whole energy.
    pub const ZERO: Self = Self(0);
    /// The largest count, 32767.
    pub const MAX: Self = Self(MOST_WHOLE_ENERGY);

    /// A count in `0..=32767`; none above it.
    #[must_use]
    pub const fn new(count: u16) -> Option<Self> {
        if count <= MOST_WHOLE_ENERGY {
            Some(Self(count))
        } else {
            None
        }
    }

    /// The count.
    #[must_use]
    pub const fn get(self) -> u16 {
        self.0
    }

    /// This count less `other`, or none when `other` is more.
    #[must_use]
    pub const fn checked_sub(self, other: Self) -> Option<Self> {
        match self.0.checked_sub(other.0) {
            Some(count) => Some(Self(count)),
            None => None,
        }
    }

    /// This count less `other`, with a floor of zero.
    #[must_use]
    pub const fn saturating_sub(self, other: Self) -> Self {
        Self(self.0.saturating_sub(other.0))
    }
}

impl TryFrom<u16> for WholeEnergy {
    type Error = &'static str;

    fn try_from(count: u16) -> Result<Self, Self::Error> {
        Self::new(count).ok_or("whole energy exceeds 32767")
    }
}

impl From<WholeEnergy> for u16 {
    fn from(count: WholeEnergy) -> Self {
        count.0
    }
}
