//! Metadata projections from the same readers the verifier uses for replay and progress.

use std::path::Path;

use serde::Serialize;
use verify::lock::Start;
use verify::replay::{
    baseline::{Baseline, Claim},
    index::{CaseId, IndexSnapshot, Responsibility},
    result::Outcome,
};

pub const USAGE: &str = "tools manifest baseline|index|domains|lock PATH";

#[derive(Serialize)]
struct IndexCase<'a> {
    id: &'a CaseId,
    responsibilities: &'a [Responsibility],
    rules: &'a [String],
}

#[derive(Serialize)]
struct BaselineCase<'a> {
    id: &'a CaseId,
    claim: Claim,
    passing: bool,
}

#[derive(Serialize)]
struct Seed<'a> {
    capture: &'a str,
    index: u32,
}

#[derive(Serialize)]
struct LockRow<'a> {
    id: &'a str,
    seed: Option<Seed<'a>>,
}

pub fn run(args: &[String]) -> Result<String, String> {
    let [kind, path] = args else {
        return Err(USAGE.to_owned());
    };
    let manifest = Path::new(path);
    let output = match kind.as_str() {
        "baseline" => {
            let baseline =
                Baseline::read(manifest).map_err(|error| format!("{path}: {error:?}"))?;
            let cases: Vec<_> = baseline
                .cases
                .iter()
                .map(|case| BaselineCase {
                    id: &case.id,
                    claim: case.claim,
                    passing: matches!(case.expected, Outcome::Pass),
                })
                .collect();
            serde_json::to_string(&cases)
        }
        "index" => {
            let snapshot =
                IndexSnapshot::read(manifest).map_err(|error| format!("{path}: {error:?}"))?;
            let cases: Vec<_> = snapshot
                .index()
                .cases
                .iter()
                .map(|case| IndexCase {
                    id: &case.id,
                    responsibilities: &case.responsibilities,
                    rules: &case.rules,
                })
                .collect();
            serde_json::to_string(&cases)
        }
        "lock" => {
            let lock = super::cache_check::read_lock(path)?;
            let rows: Vec<_> = lock
                .rows
                .iter()
                .map(|row| LockRow {
                    id: &row.id.0,
                    seed: match &row.start {
                        Start::PowerOn => None,
                        Start::Seed { capture, index } => Some(Seed {
                            capture,
                            index: *index,
                        }),
                    },
                })
                .collect();
            serde_json::to_string(&rows)
        }
        "domains" => serde_json::to_string(&verify::report::model_names(manifest)?),
        _ => return Err(USAGE.to_owned()),
    };
    output.map_err(|error| format!("{path}: {error}"))
}
