use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};

use super::{data_failure, result::Outcome};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Observation {
    pub field: String,
    pub bytes: Vec<u8>,
}

impl Observation {
    pub(crate) fn quantity(field: &str, value: i64) -> Self {
        Self {
            field: field.to_owned(),
            bytes: value.to_le_bytes().to_vec(),
        }
    }

    pub(crate) fn encoded<T: serde::Serialize + ?Sized>(
        field: &str,
        value: &T,
    ) -> Result<Self, Outcome> {
        Ok(Self {
            field: field.to_owned(),
            bytes: framed(field, value)?,
        })
    }

    pub(crate) fn unframed<T: serde::Serialize + ?Sized>(
        field: &str,
        value: &T,
    ) -> Result<Self, Outcome> {
        Ok(Self {
            field: field.to_owned(),
            bytes: encode(field, value)?,
        })
    }
}

pub(crate) struct ObservationLanes<T> {
    pub(crate) expected: T,
    pub(crate) actual: T,
}

pub(super) fn encode<T: serde::Serialize + ?Sized>(
    field: &str,
    state: &T,
) -> Result<Vec<u8>, Outcome> {
    canonical::try_to_bytes(state)
        .map(canonical::CheckpointBytes::into_vec)
        .map_err(|_| data_failure(None, &format!("canonical encoding of {field}")))
}

pub(super) fn framed<T: serde::Serialize + ?Sized>(
    field: &str,
    state: &T,
) -> Result<Vec<u8>, Outcome> {
    let bytes = encode(field, state)?;
    let length = u32::try_from(bytes.len())
        .map_err(|_| data_failure(None, &format!("observation length of {field}")))?;
    Ok([length.to_le_bytes().as_slice(), &bytes].concat())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum CompareFault {
    EmptyExpected,
    DuplicateField(String),
    MissingActual(String),
    Difference(String),
}

pub(crate) fn compare(
    expected: &[Observation],
    actual: &[Observation],
) -> Result<(), CompareFault> {
    if expected.is_empty() {
        Err(CompareFault::EmptyExpected)
    } else {
        Ok(())
    }?;
    let mut seen = BTreeSet::new();
    let mut indexed = BTreeMap::new();
    for observed in actual {
        match indexed.entry(observed.field.as_str()) {
            Entry::Occupied(mut repeated) => {
                let _ = repeated.insert(None);
            }
            Entry::Vacant(first) => {
                let _ = first.insert(Some(observed));
            }
        }
    }
    for observed in expected {
        let field = &observed.field;
        if seen.insert(field) {
            Ok(())
        } else {
            Err(CompareFault::DuplicateField(field.clone()))
        }?;
        match indexed.get(field.as_str()) {
            None => Err(CompareFault::MissingActual(field.clone())),
            Some(None) => Err(CompareFault::DuplicateField(field.clone())),
            Some(Some(value)) if value.bytes == observed.bytes => Ok(()),
            Some(Some(value)) => {
                let suffix = difference_suffix(observed, value);
                Err(CompareFault::Difference(format!("{field}{suffix}")))
            }
        }?;
    }
    Ok(())
}

fn difference_suffix(expected: &Observation, actual: &Observation) -> String {
    if expected.field == "save-files.battery" {
        battery_suffix(expected, actual)
    } else {
        super::touched_cells::difference(&expected.field, &expected.bytes, &actual.bytes)
            .unwrap_or_default()
    }
}

fn battery_suffix(expected: &Observation, actual: &Observation) -> String {
    let shared_size = expected.bytes.len().min(actual.bytes.len());
    let offset = expected
        .bytes
        .iter()
        .zip(&actual.bytes)
        .position(|(wanted, observed)| wanted != observed)
        .unwrap_or(shared_size);
    format!(".byte-{offset:04x}")
}

#[cfg(test)]
mod tests;
