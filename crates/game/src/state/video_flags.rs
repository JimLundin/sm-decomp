use serde::{Deserialize, Serialize};
use std::marker::PhantomData;

use super::video::Layer;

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

impl FromIterator<Layer> for FlagSet<Layer> {
    fn from_iter<T: IntoIterator<Item = Layer>>(members: T) -> Self {
        Self {
            bits: members
                .into_iter()
                .map(Layer::bit)
                .fold(0, std::ops::BitOr::bitor),
            members: PhantomData,
        }
    }
}

impl FlagSet<Layer> {
    #[must_use]
    pub const fn contains(&self, member: Layer) -> bool {
        (self.bits & member.bit()) != 0
    }

    pub const fn insert(&mut self, member: Layer) {
        self.bits |= member.bit();
    }

    pub const fn remove(&mut self, member: Layer) {
        self.bits &= !member.bit();
    }
}
