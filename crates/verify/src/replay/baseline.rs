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

    pub fn validated(&self, snapshot: &IndexSnapshot) -> Result<ValidatedBaseline, BaselineFault> {
        if self.format != 1 || self.index_sha256 != snapshot.sha256() {
            Err(BaselineFault::IndexPin)
        } else {
            Ok(())
        }?;
        let index = snapshot.index();
        let cases = index
            .cases
            .iter()
            .map(|case| (&case.id, case))
            .collect::<BTreeMap<&CaseId, &Case>>();
        let floors = self.floors(&cases)?;
        let unfloored = index
            .cases
            .iter()
            .find(|case| !floors.contains_key(&case.id));
        match unfloored {
            Some(case) => Err(BaselineFault::MissingCase(case.id.clone())),
            None => ValidatedBaseline::nonempty(floors),
        }
    }

    fn floors(
        &self,
        cases: &BTreeMap<&CaseId, &Case>,
    ) -> Result<BTreeMap<CaseId, CaseFloor>, BaselineFault> {
        self.cases
            .iter()
            .try_fold(BTreeMap::new(), |map, one| with_floor(map, cases, one))
    }

    pub fn check(
        &self,
        snapshot: &IndexSnapshot,
        results: &[CaseResult],
    ) -> Result<Summary, BaselineFault> {
        let ids = Vec::from_iter(snapshot.index().cases.iter().map(|case| case.id.clone()));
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

/// A baseline floor with the indexed case it was validated against.
struct CaseFloor {
    case: Case,
    floor: Floor,
}

fn with_floor(
    mut floors: BTreeMap<CaseId, CaseFloor>,
    cases: &BTreeMap<&CaseId, &Case>,
    floor: &Floor,
) -> Result<BTreeMap<CaseId, CaseFloor>, BaselineFault> {
    let Entry::Vacant(entry) = floors.entry(floor.id.clone()) else {
        return Err(BaselineFault::DuplicateCase(floor.id.clone()));
    };
    let case = cases
        .get(&floor.id)
        .copied()
        .ok_or_else(|| BaselineFault::MissingCase(floor.id.clone()))?;
    if is_valid_floor(floor) {
        Ok(())
    } else {
        Err(BaselineFault::InvalidClaim(floor.id.clone()))
    }?;
    let _ = entry.insert(CaseFloor {
        case: case.clone(),
        floor: floor.clone(),
    });
    Ok(floors)
}

fn is_valid_floor(floor: &Floor) -> bool {
    match (&floor.claim, &floor.expected, floor.counts.cuts) {
        (Claim::Behaviour, Outcome::Pass, 0) => false,
        (Claim::Boundary, Outcome::Unsupported { .. }, 0) => floor.observation_sha256.is_empty(),
        (Claim::Behaviour, Outcome::Pass, _)
        | (Claim::Boundary, Outcome::Unsupported { .. }, _) => {
            valid_hash(&floor.observation_sha256)
        }
        _ => false,
    }
}

pub struct ValidatedBaseline {
    floors: BTreeMap<CaseId, CaseFloor>,
}

/// The results read so far against a validated baseline.
struct Readings {
    ids: BTreeSet<CaseId>,
    summary: Summary,
    changed: Vec<Observed>,
}

impl Readings {
    fn unchanged(self) -> Result<Summary, BaselineFault> {
        if self.changed.is_empty() {
            Ok(self.summary)
        } else {
            Err(BaselineFault::Digest(self.changed))
        }
    }
}

impl ValidatedBaseline {
    fn nonempty(floors: BTreeMap<CaseId, CaseFloor>) -> Result<Self, BaselineFault> {
        if floors.is_empty() {
            Err(BaselineFault::Empty)
        } else {
            Ok(Self { floors })
        }
    }

    pub fn check_selected(
        &self,
        selected: &[CaseId],
        results: &[CaseResult],
    ) -> Result<Summary, BaselineFault> {
        if selected.is_empty() {
            Err(BaselineFault::Empty)
        } else {
            Ok(())
        }?;
        let expected_ids = selected.iter().try_fold(BTreeSet::new(), with_id)?;
        let read = results.iter().try_fold(
            Readings {
                ids: BTreeSet::new(),
                summary: Summary::default(),
                changed: Vec::new(),
            },
            |read, result| self.read(read, &expected_ids, result),
        )?;
        match expected_ids.difference(&read.ids).next() {
            Some(id) => Err(BaselineFault::MissingCase(id.clone())),
            None => read.unchanged(),
        }
    }

    fn read(
        &self,
        read: Readings,
        expected_ids: &BTreeSet<CaseId>,
        result: &CaseResult,
    ) -> Result<Readings, BaselineFault> {
        let ids = with_id(read.ids, &result.id)?;
        let reading = check_floor(&self.floors, expected_ids, result)?;
        let mut summary = read.summary;
        let changed = read
            .changed
            .into_iter()
            .chain(summary.record(reading))
            .collect();
        Ok(Readings {
            ids,
            summary,
            changed,
        })
    }
}

enum FloorReading {
    Passed,
    HeldBoundary,
    DigestMismatch(Observed),
}

impl Summary {
    fn record(&mut self, reading: FloorReading) -> Option<Observed> {
        match reading {
            FloorReading::Passed => {
                self.passed_cases = self.passed_cases.saturating_add(1);
                None
            }
            FloorReading::HeldBoundary => {
                self.held_boundary_cases = self.held_boundary_cases.saturating_add(1);
                self.unsupported_cases = self.unsupported_cases.saturating_add(1);
                None
            }
            FloorReading::DigestMismatch(observed) => Some(observed),
        }
    }
}

fn with_id(mut ids: BTreeSet<CaseId>, id: &CaseId) -> Result<BTreeSet<CaseId>, BaselineFault> {
    if ids.insert(id.clone()) {
        Ok(ids)
    } else {
        Err(BaselineFault::DuplicateCase(id.clone()))
    }
}

fn check_floor(
    floors: &BTreeMap<CaseId, CaseFloor>,
    expected_ids: &BTreeSet<CaseId>,
    result: &CaseResult,
) -> Result<FloorReading, BaselineFault> {
    if expected_ids.contains(&result.id) {
        Ok(())
    } else {
        Err(BaselineFault::MissingCase(result.id.clone()))
    }?;
    let CaseFloor { case, floor } = floors
        .get(&result.id)
        .ok_or_else(|| BaselineFault::MissingCase(result.id.clone()))?;
    if has_matching_metadata(case, result) {
        Ok(())
    } else {
        Err(BaselineFault::Metadata(result.id.clone()))
    }?;
    if result.outcome == floor.expected {
        Ok(())
    } else {
        Err(BaselineFault::Result(result.id.clone()))
    }?;
    if result.counts == floor.counts {
        Ok(())
    } else {
        Err(BaselineFault::Counts(result.id.clone()))
    }?;
    Ok(if result.observation_sha256 == floor.observation_sha256 {
        match floor.claim {
            Claim::Behaviour => FloorReading::Passed,
            Claim::Boundary => FloorReading::HeldBoundary,
        }
    } else {
        FloorReading::DigestMismatch(Observed {
            id: result.id.clone(),
            observation_sha256: result.observation_sha256.clone(),
        })
    })
}

fn has_matching_metadata(case: &Case, result: &CaseResult) -> bool {
    let start_cut = match case.start {
        Start::CacheCut { frame } | Start::PlayedContinuation { frame, .. } => Some(frame),
        Start::NativeOpportunity { .. }
        | Start::NativeSeed { .. }
        | Start::NativeSenderOffer { .. }
        | Start::ConstructedSenderOffer { .. } => None,
    };
    result.kind == case.kind
        && result.row == case.row
        && result.start_cut == start_cut
        && result.end_cut == case.end.cut_inclusive
        && result.limits == case.limits
}

#[cfg(test)]
mod tests;
