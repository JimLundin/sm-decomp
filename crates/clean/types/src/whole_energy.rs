use serde::{Deserialize, Serialize};

const MOST_WHOLE_ENERGY: u16 = 32767;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "u16", into = "u16")]
pub struct WholeEnergy(u16);

impl WholeEnergy {
    pub const ZERO: Self = Self(0);
    pub const MAX: Self = Self(MOST_WHOLE_ENERGY);

    #[must_use]
    pub const fn new(count: u16) -> Option<Self> {
        if count <= MOST_WHOLE_ENERGY {
            Some(Self(count))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn get(self) -> u16 {
        self.0
    }

    #[must_use]
    pub const fn checked_sub(self, other: Self) -> Option<Self> {
        match self.0.checked_sub(other.0) {
            Some(count) => Some(Self(count)),
            None => None,
        }
    }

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
