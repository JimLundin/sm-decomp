use super::index::{CaseId, CaseKind};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Outcome {
    Pass,
    Difference {
        cut: u64,
        field: String,
    },
    Unsupported {
        cut: Option<u64>,
        dependency: String,
    },
    DataFailure {
        cut: Option<u64>,
        source: String,
    },
    CheckpointFailure {
        cut: u64,
    },
}

pub(super) fn at(current: u64, outcome: Outcome) -> Outcome {
    match outcome {
        Outcome::Unsupported { cut, dependency } => Outcome::Unsupported {
            cut: cut.or(Some(current)),
            dependency,
        },
        Outcome::DataFailure { cut, source } => Outcome::DataFailure {
            cut: cut.or(Some(current)),
            source,
        },
        Outcome::Pass | Outcome::Difference { .. } | Outcome::CheckpointFailure { .. } => outcome,
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Counts {
    pub cuts: usize,
    pub fields: usize,
    pub outputs: usize,
    pub publications: usize,
    pub replies: usize,
    pub null_cuts: usize,
    pub null_fields: usize,
    pub restorations: usize,
    pub pending_boundaries: usize,
    pub pending_restorations: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaseResult {
    pub id: CaseId,
    pub kind: CaseKind,
    pub row: String,
    pub start_cut: Option<u64>,
    pub end_cut: u64,
    pub counts: Counts,
    pub outcome: Outcome,
    pub observation_sha256: String,
    pub limits: Vec<String>,
}

impl CaseResult {
    #[must_use]
    pub fn has_passed(&self) -> bool {
        self.outcome == Outcome::Pass
    }
}
