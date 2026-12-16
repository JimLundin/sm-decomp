use super::{camera, compare::Observation, readers::record, result::Outcome};
use crate::cache::Cache;
use crate::lock::{Lock, RowId, Sha256};
use serde::Serialize;
use std::path::Path;

#[derive(Serialize)]
pub struct Reference {
    cut: u64,
    preceding_wram_sha256: String,
    changed_from_control: Option<String>,
    changed_from_predecessor: Option<String>,
    step_refusal: Option<Outcome>,
}

fn first_change(left: &[Observation], right: &[Observation]) -> Option<String> {
    left.iter()
        .zip(right)
        .find(|(left, right)| left != right)
        .map(|(left, _)| left.field.clone())
}

fn open(lock: &Lock, root: &Path, id: &str) -> Result<Cache, String> {
    let row = lock
        .row(&RowId(id.to_owned()))
        .ok_or_else(|| "unknown camera row".to_owned())?;
    Cache::open(root, row).map_err(|_| "camera cache does not match lock".to_owned())
}

pub fn compare(
    lock_path: &Path,
    root: &Path,
    control: &str,
    candidate: &str,
    cut: u64,
) -> Result<Reference, String> {
    let preceding = cut
        .checked_sub(1)
        .ok_or_else(|| "camera requires a preceding cut".to_owned())?;
    let lock = Lock::read(lock_path).map_err(|_| "invalid camera lock".to_owned())?;
    let mut control = open(&lock, root, control)?;
    let mut candidate = open(&lock, root, candidate)?;
    let prior = record(&mut candidate, preceding).map_err(|error| format!("{error:?}"))?;
    let current = record(&mut candidate, cut).map_err(|error| format!("{error:?}"))?;
    let stock = record(&mut control, cut).map_err(|error| format!("{error:?}"))?;
    let step_refusal = camera::validate_step(&prior.wram, &current.wram).err();
    let expected = |wram: &[u8]| camera::expected(wram).map_err(|error| format!("{error:?}"));
    let current = expected(&current.wram)?;
    Ok(Reference {
        cut,
        preceding_wram_sha256: Sha256::of(&prior.wram).to_string(),
        changed_from_control: first_change(&current, &expected(&stock.wram)?),
        changed_from_predecessor: first_change(&current, &expected(&prior.wram)?),
        step_refusal,
    })
}
