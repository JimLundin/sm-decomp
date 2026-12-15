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

    pub fn encoded<T: serde::Serialize>(field: impl Into<String>, value: &T) -> Self {
        Self {
            field: field.into(),
            bytes: framed(value),
        }
    }
}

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
                let suffix = difference_suffix(observed, actual);
                return Err(CompareFault::Difference(format!(
                    "{}{suffix}",
                    observed.field
                )));
            }
        }
    }
    Ok(())
}

fn difference_suffix(expected: &Observation, actual: &Observation) -> String {
    if expected.field != "save-files.battery" {
        return super::touched_cells::difference(&expected.field, &expected.bytes, &actual.bytes)
            .unwrap_or_default();
    }
    let shared_size = expected.bytes.len().min(actual.bytes.len());
    let offset = expected
        .bytes
        .iter()
        .zip(&actual.bytes)
        .position(|(expected, actual)| expected != actual)
        .unwrap_or(shared_size);
    format!(".byte-{offset:04x}")
}

#[cfg(test)]
mod tests;
