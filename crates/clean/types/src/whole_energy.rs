use crate::bounded::Bounded;
use crate::bounded::bounded_quantity;

const MOST_WHOLE_ENERGY: u16 = 32767;

bounded_quantity! {
    pub struct WholeEnergy(Bounded<u16, 0, MOST_WHOLE_ENERGY>) as u16;
}

impl WholeEnergy {
    pub const ZERO: Self = Self(Bounded::LOWEST);
    pub const MAX: Self = Self(Bounded::HIGHEST);

    #[must_use]
    pub const fn checked_sub(self, other: Self) -> Option<Self> {
        match self.get().checked_sub(other.get()) {
            Some(count) => Self::new(count),
            None => None,
        }
    }

    #[must_use]
    pub const fn saturating_sub(self, other: Self) -> Self {
        match self.checked_sub(other) {
            Some(energy) => energy,
            None => Self::ZERO,
        }
    }
}
