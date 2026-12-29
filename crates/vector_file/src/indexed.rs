use std::collections::BTreeMap;

use serde::Deserialize;

use crate::ListError;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IndexedEntry<T> {
    pub index: u8,
    pub value: T,
}

#[derive(Deserialize)]
#[serde(try_from = "Vec<IndexedEntry<T>>")]
pub struct Indexed<T>(pub BTreeMap<u8, T>);

impl<T> TryFrom<Vec<IndexedEntry<T>>> for Indexed<T> {
    type Error = ListError;

    fn try_from(entries: Vec<IndexedEntry<T>>) -> Result<Self, Self::Error> {
        let supplied = entries.len();
        let by_index: BTreeMap<u8, T> = entries
            .into_iter()
            .map(|IndexedEntry { index, value }| (index, value))
            .collect();
        if by_index.len() == supplied {
            Ok(Self(by_index))
        } else {
            Err(ListError::DuplicateIndex)
        }
    }
}

#[cfg(test)]
mod tests;
