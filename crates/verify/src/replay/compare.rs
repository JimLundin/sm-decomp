use std::collections::{BTreeMap, BTreeSet};

use super::{data_failure, result::Outcome};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Observation {
    pub field: String,
    pub bytes: Vec<u8>,
}

pub(super) fn word_bytes(words: impl IntoIterator<Item = u16>) -> Vec<u8> {
    words.into_iter().flat_map(u16::to_le_bytes).collect()
}

impl Observation {
    pub(crate) fn quantity(field: impl Into<String>, value: i64) -> Self {
        Self {
            field: field.into(),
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

pub(super) struct Row<S, R, V> {
    name: &'static str,
    recorded: R,
    played: fn(&S) -> V,
}

impl<S, R, V> Row<S, R, V> {
    pub(crate) const fn new(name: &'static str, recorded: R, played: fn(&S) -> V) -> Self {
        Self {
            name,
            recorded,
            played,
        }
    }
}

pub(super) fn recorded_rows<S, R, V, E>(
    rows: &[Row<S, R, V>],
    mut read: impl FnMut(&R) -> Result<V, E>,
    encode: impl Fn(&str, V) -> Observation,
) -> Result<Vec<Observation>, E> {
    rows.iter()
        .map(|row| Ok(encode(row.name, read(&row.recorded)?)))
        .collect()
}

pub(crate) struct ObservationLanes<T> {
    pub(crate) expected: T,
    pub(crate) actual: T,
}

pub(super) fn played_rows<S, R, V>(
    rows: &[Row<S, R, V>],
    state: &S,
    encode: impl Fn(&str, V) -> Observation,
) -> Vec<Observation> {
    rows.iter()
        .map(|row| encode(row.name, (row.played)(state)))
        .collect()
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
        return Err(CompareFault::EmptyExpected);
    }
    let mut seen = BTreeSet::new();
    let mut indexed = BTreeMap::new();
    for observed in actual {
        let _ = indexed
            .entry(observed.field.as_str())
            .and_modify(|entry| *entry = None)
            .or_insert(Some(observed));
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
    if expected.field != "save-files.battery" {
        return super::touched_cells::difference(&expected.field, &expected.bytes, &actual.bytes)
            .unwrap_or_default();
    }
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
