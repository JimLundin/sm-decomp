use core::cmp::Ordering;
use serde::{Deserialize, Deserializer, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Row<K, V> {
    pub key: K,
    pub value: V,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum TableError {
    #[error("duplicate key")]
    DuplicateKey,
    #[error("unordered keys")]
    UnorderedKeys,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct Table<K, V> {
    rows: Vec<Row<K, V>>,
}

impl<K: Ord + Copy, V> Table<K, V> {
    pub fn new(mut rows: Vec<Row<K, V>>) -> Result<Self, TableError> {
        rows.sort_unstable_by_key(|row| row.key);
        Self::from_sorted(rows)
    }

    fn from_sorted(rows: Vec<Row<K, V>>) -> Result<Self, TableError> {
        for (left, right) in rows.iter().zip(rows.iter().skip(1)) {
            match left.key.cmp(&right.key) {
                Ordering::Less => (),
                Ordering::Equal => return Err(TableError::DuplicateKey),
                Ordering::Greater => return Err(TableError::UnorderedKeys),
            }
        }
        Ok(Self { rows })
    }

    #[must_use]
    pub fn get(&self, key: K) -> Option<&V> {
        let index = self.rows.binary_search_by_key(&key, |row| row.key).ok()?;
        self.rows.get(index).map(|row| &row.value)
    }
}

impl<K, V> Table<K, V> {
    pub fn iter(&self) -> impl Iterator<Item = &Row<K, V>> {
        self.rows.iter()
    }

    #[must_use]
    pub const fn len(&self) -> usize {
        self.rows.len()
    }

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }
}

impl<K, V> Default for Table<K, V> {
    fn default() -> Self {
        Self { rows: Vec::new() }
    }
}

impl<'de, K: Deserialize<'de> + Ord + Copy, V: Deserialize<'de>> Deserialize<'de> for Table<K, V> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::from_sorted(Vec::deserialize(deserializer)?).map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests;
