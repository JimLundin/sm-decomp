use super::{
    Sources, camera, compare::Observation, digest_bytes, failure_text, readers::record,
    result::Outcome, row_cache,
};
use crate::cache::Cache;
use crate::lock::Sha256;
use serde::Serialize;
use std::collections::BTreeMap;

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
        .position(|(before, after)| before != after)
        .and_then(|index| left.get(index))
        .map(|before| before.field.clone())
}

fn changes(
    prior: &[Observation; camera::FIELDS],
    current: &[Observation; camera::FIELDS],
) -> BTreeMap<String, String> {
    prior
        .iter()
        .zip(current)
        .filter(|(previous, next)| previous.bytes != next.bytes)
        .map(|(previous, next)| (next.field.clone(), change_digest(previous, next)))
        .collect()
}

fn change_digest(previous: &Observation, next: &Observation) -> String {
    Sha256::of(&[previous.bytes.as_slice(), next.bytes.as_slice()].concat()).to_string()
}

fn expected(wram: &[u8]) -> Result<[Observation; camera::FIELDS], String> {
    camera::reading(wram).map_err(|error| failure_text(&error))
}

struct CutReference {
    reference: Reference,
    digest: Vec<u8>,
}

fn reference(
    candidate: &mut Cache,
    cut: u64,
    control: Option<&[Observation; camera::FIELDS]>,
) -> Result<CutReference, String> {
    let preceding = cut
        .checked_sub(1)
        .ok_or_else(|| "camera requires a preceding cut".to_owned())?;
    let prior = record(candidate, preceding).map_err(|error| failure_text(&error))?;
    let current = record(candidate, cut).map_err(|error| failure_text(&error))?;
    let step_refusal = camera::validate_step(&prior.wram, &current.wram).err();
    let before = expected(&prior.wram)?;
    let after = expected(&current.wram)?;
    let cut_bytes = digest_bytes(cut, &after).map_err(|error| failure_text(&error))?;
    let reference = Reference {
        cut,
        preceding_wram_sha256: Sha256::of(&prior.wram).to_string(),
        changed_from_control: control.and_then(|stock| first_change(&after, stock)),
        changed_from_predecessor: first_change(&after, &before),
        step_refusal,
        observation_sha256: Sha256::of(&cut_bytes).to_string(),
        fields: after.len(),
        changes: changes(&before, &after),
    };
    Ok(CutReference {
        reference,
        digest: cut_bytes,
    })
}

pub fn compare(
    sources: &Sources,
    control: &str,
    candidate: &str,
    cut: u64,
) -> Result<Reference, String> {
    let mut control_cache =
        row_cache(sources, control, cut).map_err(|error| failure_text(&error))?;
    let mut candidate_cache =
        row_cache(sources, candidate, cut).map_err(|error| failure_text(&error))?;
    let stock = record(&mut control_cache, cut).map_err(|error| failure_text(&error))?;
    let CutReference { reference, .. } =
        reference(&mut candidate_cache, cut, Some(&expected(&stock.wram)?))?;
    Ok(reference)
}

pub fn window(sources: &Sources, candidate: &str, first: u64, last: u64) -> Result<Window, String> {
    if first == 0 || first > last {
        Err("invalid camera window".to_owned())
    } else {
        let mut last_cache =
            row_cache(sources, candidate, last).map_err(|error| failure_text(&error))?;
        let cuts = (first..=last)
            .map(|cut| reference(&mut last_cache, cut, None))
            .collect::<Result<Vec<CutReference>, String>>()?;
        let digest: Vec<u8> = cuts
            .iter()
            .flat_map(|cut| cut.digest.iter().copied())
            .collect();
        Ok(Window {
            reference_sha256: Sha256::of(&digest).to_string(),
            cuts: cuts.into_iter().map(|cut| cut.reference).collect(),
        })
    }
}
