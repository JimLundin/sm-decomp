use serde::{Deserialize, Serialize};
use std::marker::PhantomData;

pub trait Flag: Copy {
    fn bit(self) -> u32;
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct FlagSet<E> {
    pub bits: u32,
    pub members: PhantomData<E>,
}

impl<E> Default for FlagSet<E> {
    fn default() -> Self {
        Self {
            bits: 0,
            members: PhantomData,
        }
    }
}

impl<E> FlagSet<E> {
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.bits == 0
    }

    #[must_use]
    pub const fn difference(&self, other: &Self) -> Self {
        Self {
            bits: self.bits & !other.bits,
            members: PhantomData,
        }
    }
}

impl<E: Flag> FromIterator<E> for FlagSet<E> {
    fn from_iter<T: IntoIterator<Item = E>>(members: T) -> Self {
        Self {
            bits: members
                .into_iter()
                .map(E::bit)
                .fold(0, std::ops::BitOr::bitor),
            members: PhantomData,
        }
    }
}

impl<E: Flag> FlagSet<E> {
    #[must_use]
    pub fn contains(&self, member: E) -> bool {
        (self.bits & member.bit()) != 0
    }

    pub fn insert(&mut self, member: E) {
        self.bits |= member.bit();
    }

    pub fn remove(&mut self, member: E) {
        self.bits &= !member.bit();
    }
}
