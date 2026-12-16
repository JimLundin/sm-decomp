use super::{
    append_digest, camera, compare::Observation, failure_text, readers::record, result::Outcome,
};
use crate::cache::Cache;
use crate::lock::{Lock, RowId, Sha256};
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Serialize)]
pub struct Reference {
    cut: u64,
    preceding_wram_sha256: String,
    changed_from_control: Option<String>,
    changed_from_predecessor: Option<String>,
    step_refusal: Option<Outcome>,
    observation_sha256: String,
    fields: usize,
    changes: BTreeMap<String, String>,
}

#[derive(Serialize)]
pub struct Window {
    reference_sha256: String,
    cuts: Vec<Reference>,
}

fn first_change(left: &[Observation], right: &[Observation]) -> Option<String> {
    left.iter()
        .zip(right)
        .find(|(left, right)| left != right)
        .map(|(left, _)| left.field.clone())
}

fn changes(prior: &[Observation], current: &[Observation]) -> BTreeMap<String, String> {
    prior
        .iter()
        .zip(current)
        .filter(|(prior, current)| prior.bytes != current.bytes)
        .map(|(prior, current)| {
            (
                current.field.clone(),
                Sha256::of(&[prior.bytes.as_slice(), current.bytes.as_slice()].concat())
                    .to_string(),
            )
        })
        .collect()
}

fn open(lock: &Lock, root: &Path, id: &str) -> Result<Cache, String> {
    let row = lock
        .row(&RowId(id.to_owned()))
        .ok_or_else(|| "unknown camera row".to_owned())?;
    Cache::open(root, row).map_err(|_| "camera cache does not match lock".to_owned())
}

fn expected(wram: &[u8]) -> Result<Vec<Observation>, String> {
    camera::expected(wram).map_err(|error| failure_text(&error))
}

fn reference(
    candidate: &mut Cache,
    cut: u64,
    control: Option<&[Observation]>,
    digest: &mut Vec<u8>,
) -> Result<Reference, String> {
    let preceding = cut
        .checked_sub(1)
        .ok_or_else(|| "camera requires a preceding cut".to_owned())?;
    let prior = record(candidate, preceding).map_err(|error| failure_text(&error))?;
    let current = record(candidate, cut).map_err(|error| failure_text(&error))?;
    let step_refusal = camera::validate_step(&prior.wram, &current.wram).err();
    let before = expected(&prior.wram)?;
    let after = expected(&current.wram)?;
    let mut cut_bytes = Vec::new();
    append_digest(&mut cut_bytes, cut, &after);
    digest.extend_from_slice(&cut_bytes);
    Ok(Reference {
        cut,
        preceding_wram_sha256: Sha256::of(&prior.wram).to_string(),
        changed_from_control: control.and_then(|stock| first_change(&after, stock)),
        changed_from_predecessor: first_change(&after, &before),
        step_refusal,
        observation_sha256: Sha256::of(&cut_bytes).to_string(),
        fields: after.len(),
        changes: changes(&before, &after),
    })
}

pub fn compare(
    lock_path: &Path,
    root: &Path,
    control: &str,
    candidate: &str,
    cut: u64,
) -> Result<Reference, String> {
    let lock = Lock::read(lock_path).map_err(|_| "invalid camera lock".to_owned())?;
    let mut control = open(&lock, root, control)?;
    let mut candidate = open(&lock, root, candidate)?;
    let stock = record(&mut control, cut).map_err(|error| failure_text(&error))?;
    reference(
        &mut candidate,
        cut,
        Some(&expected(&stock.wram)?),
        &mut Vec::new(),
    )
}

pub fn window(
    lock_path: &Path,
    root: &Path,
    candidate: &str,
    first: u64,
    last: u64,
) -> Result<Window, String> {
    if first == 0 || first > last {
        return Err("invalid camera window".to_owned());
    }
    let lock = Lock::read(lock_path).map_err(|_| "invalid camera lock".to_owned())?;
    let mut candidate = open(&lock, root, candidate)?;
    let mut digest = Vec::new();
    let cuts = (first..=last)
        .map(|cut| reference(&mut candidate, cut, None, &mut digest))
        .collect::<Result<_, _>>()?;
    Ok(Window {
        reference_sha256: Sha256::of(&digest).to_string(),
        cuts,
    })
}
