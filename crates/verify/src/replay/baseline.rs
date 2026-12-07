use super::index::{Case, CaseId, IndexSnapshot, Start, valid_hash};
use super::result::{CaseResult, Counts, Outcome};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, btree_map::Entry};
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Claim {
    Behaviour,
    Boundary,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Floor {
    pub id: CaseId,
    pub claim: Claim,
    pub expected: Outcome,
    pub counts: Counts,
    pub observation_sha256: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Baseline {
    pub format: u16,
    pub index_sha256: String,
    #[serde(rename = "case")]
    pub cases: Vec<Floor>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BaselineFault {
    Missing,
    Syntax,
    IndexPin,
    MissingCase(CaseId),
    DuplicateCase(CaseId),
    InvalidClaim(CaseId),
    Metadata(CaseId),
    Result(CaseId),
    Counts(CaseId),
    Digest(Vec<Observed>),
    Empty,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Observed {
    pub id: CaseId,
    pub observation_sha256: String,
}

impl core::fmt::Debug for Observed {
    fn fmt(&self, text: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(text, "{}={}", self.id.0, self.observation_sha256)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Summary {
    pub passed_cases: usize,
    pub held_boundary_cases: usize,
    pub unsupported_cases: usize,
}

impl Baseline {
    pub fn read(path: &Path) -> Result<Self, BaselineFault> {
        let text = std::fs::read_to_string(path).map_err(|_| BaselineFault::Missing)?;
        toml::from_str(&text).map_err(|_| BaselineFault::Syntax)
    }

    pub fn validate_index(&self, snapshot: &IndexSnapshot) -> Result<(), BaselineFault> {
        self.validated(snapshot).map(|_| ())
    }

    pub fn validated<'a>(
        &'a self,
        snapshot: &'a IndexSnapshot,
    ) -> Result<ValidatedBaseline<'a>, BaselineFault> {
        if self.format != 1 || self.index_sha256 != snapshot.sha256() {
            return Err(BaselineFault::IndexPin);
        }
        let index = snapshot.index();
        let cases: BTreeMap<_, _> = index.cases.iter().map(|case| (&case.id, case)).collect();
        let mut floors = BTreeMap::new();
        for floor in &self.cases {
            let Entry::Vacant(entry) = floors.entry(&floor.id) else {
                return Err(BaselineFault::DuplicateCase(floor.id.clone()));
            };
            let case = cases
                .get(&floor.id)
                .ok_or_else(|| BaselineFault::MissingCase(floor.id.clone()))?;
            let valid = match (&floor.claim, &floor.expected) {
                (Claim::Behaviour, Outcome::Pass) => {
                    floor.counts.cuts > 0 && valid_hash(&floor.observation_sha256)
                }
                (Claim::Boundary, Outcome::Unsupported { .. }) => {
                    if floor.counts.cuts == 0 {
                        floor.observation_sha256.is_empty()
                    } else {
                        valid_hash(&floor.observation_sha256)
                    }
                }
                _ => false,
            };
            if !valid {
                return Err(BaselineFault::InvalidClaim(floor.id.clone()));
            }
            entry.insert((*case, floor));
        }
        for case in &index.cases {
            if !floors.contains_key(&case.id) {
                return Err(BaselineFault::MissingCase(case.id.clone()));
            }
        }
        if floors.is_empty() {
            return Err(BaselineFault::Empty);
        }
        Ok(ValidatedBaseline { floors })
    }

    pub fn check(
        &self,
        snapshot: &IndexSnapshot,
        results: &[CaseResult],
    ) -> Result<Summary, BaselineFault> {
        let ids: Vec<_> = snapshot
            .index()
            .cases
            .iter()
            .map(|case| case.id.clone())
            .collect();
        self.check_selected(snapshot, &ids, results)
    }

    pub fn check_selected(
        &self,
        snapshot: &IndexSnapshot,
        selected: &[CaseId],
        results: &[CaseResult],
    ) -> Result<Summary, BaselineFault> {
        self.validated(snapshot)?.check_selected(selected, results)
    }
}

pub struct ValidatedBaseline<'a> {
    floors: BTreeMap<&'a CaseId, (&'a Case, &'a Floor)>,
}

impl ValidatedBaseline<'_> {
    pub fn check_selected(
        &self,
        selected: &[CaseId],
        results: &[CaseResult],
    ) -> Result<Summary, BaselineFault> {
        if selected.is_empty() {
            return Err(BaselineFault::Empty);
        }
        let mut expected_ids = BTreeSet::new();
        for id in selected {
            if !expected_ids.insert(id) {
                return Err(BaselineFault::DuplicateCase(id.clone()));
            }
        }
        let mut ids = BTreeSet::new();
        let mut summary = Summary::default();
        let mut changed = Vec::new();
        for result in results {
            if !ids.insert(&result.id) {
                return Err(BaselineFault::DuplicateCase(result.id.clone()));
            }
            if !expected_ids.contains(&result.id) {
                return Err(BaselineFault::MissingCase(result.id.clone()));
            }
            let (case, floor) = self
                .floors
                .get(&result.id)
                .ok_or_else(|| BaselineFault::MissingCase(result.id.clone()))?;
            let start_cut = match case.start {
                Start::CacheCut { frame }
                | Start::NativeRecord { frame, .. }
                | Start::PlayedContinuation { frame, .. } => Some(frame),
                Start::NativeOpportunity { .. }
                | Start::NativeSeed { .. }
                | Start::NativeSenderOffer { .. }
                | Start::ConstructedSenderOffer { .. } => None,
            };
            if result.kind != case.kind
                || result.row != case.row
                || result.start_cut != start_cut
                || result.end_cut != case.end.cut_inclusive
                || result.limits != case.limits
            {
                return Err(BaselineFault::Metadata(result.id.clone()));
            }
            if result.outcome != floor.expected {
                return Err(BaselineFault::Result(result.id.clone()));
            }
            if result.counts != floor.counts {
                return Err(BaselineFault::Counts(result.id.clone()));
            }
            if result.observation_sha256 != floor.observation_sha256 {
                changed.push(Observed {
                    id: result.id.clone(),
                    observation_sha256: result.observation_sha256.clone(),
                });
                continue;
            }
            match floor.claim {
                Claim::Behaviour => summary.passed_cases = summary.passed_cases.saturating_add(1),
                Claim::Boundary => {
                    summary.held_boundary_cases = summary.held_boundary_cases.saturating_add(1);
                }
            }
            if matches!(result.outcome, Outcome::Unsupported { .. }) {
                summary.unsupported_cases = summary.unsupported_cases.saturating_add(1);
            }
        }
        for id in expected_ids {
            if !ids.contains(id) {
                return Err(BaselineFault::MissingCase(id.clone()));
            }
        }
        if !changed.is_empty() {
            return Err(BaselineFault::Digest(changed));
        }
        Ok(summary)
    }
}

#[cfg(test)]
mod tests;
