//! Exact first-difference comparison over declared independent observations.

use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Observation {
    pub field: String,
    pub bytes: Vec<u8>,
}

impl Observation {
    pub fn quantity(field: impl Into<String>, value: i64) -> Self {
        Self {
            field: field.into(),
            bytes: value.to_le_bytes().to_vec(),
        }
    }
}

/// A clean model's State as an observation writes it: a `u32` little-endian length, then the
/// State's bytes. The recorded digests were taken over this frame.
pub fn framed<T: serde::Serialize>(state: &T) -> Vec<u8> {
    let bytes = canonical::to_bytes(state);
    let length = u32::try_from(bytes.len()).unwrap_or(u32::MAX);
    [length.to_le_bytes().as_slice(), &bytes].concat()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CompareFault {
    EmptyExpected,
    DuplicateField(String),
    MissingActual(String),
    Difference(String),
}

pub fn compare(expected: &[Observation], actual: &[Observation]) -> Result<(), CompareFault> {
    if expected.is_empty() {
        return Err(CompareFault::EmptyExpected);
    }
    let mut seen = BTreeSet::new();
    let mut indexed = BTreeMap::new();
    let mut duplicates = BTreeSet::new();
    for observed in actual {
        if indexed.insert(observed.field.as_str(), observed).is_some() {
            duplicates.insert(observed.field.as_str());
        }
    }
    for observed in expected {
        if !seen.insert(&observed.field) {
            return Err(CompareFault::DuplicateField(observed.field.clone()));
        }
        if duplicates.contains(observed.field.as_str()) {
            return Err(CompareFault::DuplicateField(observed.field.clone()));
        }
        match indexed.get(observed.field.as_str()) {
            None => return Err(CompareFault::MissingActual(observed.field.clone())),
            Some(actual) if actual.bytes == observed.bytes => {}
            Some(actual) => {
                let suffix = if observed.field == "save-files.battery" {
                    let offset = observed
                        .bytes
                        .iter()
                        .zip(&actual.bytes)
                        .position(|(expected, actual)| expected != actual)
                        .unwrap_or_else(|| observed.bytes.len().min(actual.bytes.len()));
                    format!(".byte-{offset:04x}")
                } else if ["movement.reached.complete", "movement.inside"]
                    .contains(&observed.field.as_str())
                {
                    super::touched_cells::difference(&observed.bytes, &actual.bytes)
                        .unwrap_or_default()
                } else {
                    String::new()
                };
                return Err(CompareFault::Difference(format!(
                    "{}{suffix}",
                    observed.field
                )));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
