use core::iter::{Chain, Once, once};
use core::slice;
use std::vec;

use serde::Deserialize;

use crate::ListError;

#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(try_from = "Vec<T>")]
pub struct NonEmpty<T> {
    first: T,
    rest: Vec<T>,
}

impl<T> TryFrom<Vec<T>> for NonEmpty<T> {
    type Error = ListError;

    fn try_from(values: Vec<T>) -> Result<Self, Self::Error> {
        let mut items = values.into_iter();
        Ok(Self {
            first: items.next().ok_or(ListError::Empty)?,
            rest: items.collect(),
        })
    }
}

impl<T> NonEmpty<T> {
    #[must_use]
    pub const fn first(&self) -> &T {
        &self.first
    }

    #[must_use]
    pub const fn len(&self) -> usize {
        self.rest.len().strict_add(1)
    }

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn iter_mut(&mut self) -> Chain<Once<&mut T>, slice::IterMut<'_, T>> {
        once(&mut self.first).chain(&mut self.rest)
    }

    pub fn iter(&self) -> Chain<Once<&T>, slice::Iter<'_, T>> {
        once(&self.first).chain(&self.rest)
    }
}

impl<'a, T> IntoIterator for &'a mut NonEmpty<T> {
    type Item = &'a mut T;
    type IntoIter = Chain<Once<&'a mut T>, slice::IterMut<'a, T>>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter_mut()
    }
}

impl<'a, T> IntoIterator for &'a NonEmpty<T> {
    type Item = &'a T;
    type IntoIter = Chain<Once<&'a T>, slice::Iter<'a, T>>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<T> IntoIterator for NonEmpty<T> {
    type Item = T;
    type IntoIter = Chain<Once<T>, vec::IntoIter<T>>;

    fn into_iter(self) -> Self::IntoIter {
        once(self.first).chain(self.rest)
    }
}
