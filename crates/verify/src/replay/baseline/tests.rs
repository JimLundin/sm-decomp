use super::{Baseline, BaselineFault, Claim, Floor, Observed};
use crate::replay::{
    index::IndexSnapshot,
    result::{CaseResult, Counts, Outcome},
};

struct BaselineFixture {
    snapshot: IndexSnapshot,
    baseline: Baseline,
    result: CaseResult,
}

fn fixture() -> BaselineFixture {
    let text = crate::replay::REPLAY_INDEX_TEXT;
    let (second_case, _) = text.match_indices("[[case]]").nth(1).unwrap();
    let snapshot = IndexSnapshot::parse(text.get(..second_case).unwrap()).unwrap();
    let case = snapshot.index().cases.first().unwrap();
    let hash = "0".repeat(64);
    let counts = Counts {
        cuts: 1,
        outputs: 4,
        restorations: 1,
        ..Counts::default()
    };
    let result = CaseResult {
        id: case.id.clone(),
        kind: case.kind,
        row: case.row.clone(),
        start_cut: Some(155),
        end_cut: 156,
        counts: counts.clone(),
        outcome: Outcome::Pass,
        observation_sha256: hash.clone(),
        limits: case.limits.clone(),
    };
    let baseline = Baseline {
        format: 1,
        index_sha256: snapshot.sha256().to_owned(),
        cases: Vec::from([Floor {
            id: case.id.clone(),
            claim: Claim::Behaviour,
            expected: Outcome::Pass,
            counts,
            observation_sha256: hash,
        }]),
    };
    BaselineFixture {
        snapshot,
        baseline,
        result,
    }
}

const INVENTED_INDEX: &str = r#"
format = 2
engine_api = "production-v1"
observation_schema = "semantic-v1"
lock = "invented-lock.toml"

[[case]]
id = "blocks/invented"
description = "Hold the unsupported block reaction boundary."
kind = "scoped"
row = "invented-row"
start = { source = "cache-cut", frame = 0 }
end = { cut_inclusive = 1 }
rules = []
profile = "reference"
responsibilities = ["blocks"]
content = "player-rom-import"
inputs = "unavailable"
expectations = { provider = "pinned-record-cache", fields = [], outputs = [] }
checkpoints = "omitted"
limits = ["invented scope A"]
borrowed = []
"#;

#[test]
fn loaded_declarations_keep_their_identity_after_file_replacement() {
    let text_a = INVENTED_INDEX;
    let text_b = text_a.replace("invented scope A", "invented scope B");
    let dir = std::env::temp_dir().join(format!("replay-index-snapshot-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("index.toml");
    std::fs::write(&path, text_a).unwrap();
    let a = crate::replay::read_index(&path).unwrap();
    std::fs::write(&path, &text_b).unwrap();
    let b = crate::replay::read_index(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    std::fs::remove_dir(&dir).unwrap();

    assert_eq!(
        a.index().cases.first().unwrap().limits,
        ["invented scope A"]
    );
    assert_eq!(
        b.index().cases.first().unwrap().limits,
        ["invented scope B"]
    );
    assert_eq!(
        a.sha256(),
        crate::lock::Sha256::of(text_a.as_bytes()).to_string()
    );
    assert_eq!(
        b.sha256(),
        crate::lock::Sha256::of(text_b.as_bytes()).to_string()
    );
    assert_ne!(a.sha256(), b.sha256());

    let repinned = repinned(&a, &b);
    assert_eq!(repinned.validate_index(&b), Ok(()));
    assert_eq!(repinned.validate_index(&a), Err(BaselineFault::IndexPin));
}

fn repinned(a: &IndexSnapshot, b: &IndexSnapshot) -> Baseline {
    let baseline = Baseline {
        format: 1,
        index_sha256: a.sha256().to_owned(),
        cases: Vec::from([Floor {
            id: a.index().cases.first().unwrap().id.clone(),
            claim: Claim::Boundary,
            expected: Outcome::Unsupported {
                cut: None,
                dependency: "invented producer".to_owned(),
            },
            counts: Counts::default(),
            observation_sha256: String::new(),
        }]),
    };
    assert_eq!(baseline.validate_index(a), Ok(()));
    Baseline {
        index_sha256: b.sha256().to_owned(),
        ..baseline
    }
}

#[test]
fn a_validated_pair_requires_each_selected_case_exactly_once() {
    let BaselineFixture {
        snapshot,
        mut baseline,
        result,
    } = fixture();
    let selected = std::slice::from_ref(&result.id);
    let validated = baseline.validated(&snapshot).unwrap();
    assert_eq!(
        validated.check_selected(selected, &[]),
        Err(BaselineFault::MissingCase(result.id.clone()))
    );
    assert_eq!(
        validated.check_selected(selected, &[result.clone(), result.clone()]),
        Err(BaselineFault::DuplicateCase(result.id.clone()))
    );

    let floor = baseline.cases.first().unwrap().clone();
    baseline.cases.push(floor);
    assert_eq!(
        baseline.validated(&snapshot).err(),
        Some(BaselineFault::DuplicateCase(result.id.clone()))
    );
    baseline.cases.clear();
    assert_eq!(
        baseline.validated(&snapshot).err(),
        Some(BaselineFault::MissingCase(result.id.clone()))
    );
}

#[test]
fn exact_receipt_metadata_and_observation_atoms_are_required() {
    let BaselineFixture {
        snapshot,
        baseline,
        result,
    } = fixture();
    assert_eq!(
        baseline
            .check(&snapshot, std::slice::from_ref(&result))
            .unwrap()
            .passed_cases,
        1
    );
    refuses_changed_metadata(&baseline, &snapshot, &result);
    refuses_changed_receipts(&baseline, &snapshot, &result);
}

fn refuses_changed_receipts(baseline: &Baseline, snapshot: &IndexSnapshot, result: &CaseResult) {
    let validated = baseline.validated(snapshot).unwrap();
    let selected = std::slice::from_ref(&result.id);
    let base = result.clone();
    let counts = base.counts;
    let invalid = CaseResult {
        counts: Counts {
            outputs: 3,
            ..counts
        },
        ..base
    };
    assert_eq!(
        validated.check_selected(selected, &[invalid]),
        Err(BaselineFault::Counts(result.id.clone()))
    );
    let inconsistent = CaseResult {
        outcome: Outcome::CheckpointFailure { cut: 156 },
        ..result.clone()
    };
    assert_eq!(
        validated.check_selected(selected, &[inconsistent]),
        Err(BaselineFault::Result(result.id.clone()))
    );
    let modified = CaseResult {
        observation_sha256: "f".repeat(64),
        ..result.clone()
    };
    assert_eq!(
        validated.check_selected(selected, &[modified]),
        Err(BaselineFault::Digest(vec![Observed {
            id: result.id.clone(),
            observation_sha256: "f".repeat(64),
        }]))
    );
}

fn refuses_changed_metadata(baseline: &Baseline, snapshot: &IndexSnapshot, result: &CaseResult) {
    let forged = CaseResult {
        kind: crate::replay::index::CaseKind::Integrated,
        ..result.clone()
    };
    assert_eq!(
        baseline.check(snapshot, &[forged]).err(),
        Some(BaselineFault::Metadata(result.id.clone()))
    );
    let altered = CaseResult {
        row: format!("{}-other", result.row),
        ..result.clone()
    };
    assert_eq!(
        baseline.check(snapshot, &[altered]).err(),
        Some(BaselineFault::Metadata(result.id.clone()))
    );
}

#[test]
fn boundary_credit_requires_an_unsupported_result() {
    let BaselineFixture {
        snapshot,
        baseline,
        result: CaseResult { id, .. },
    } = fixture();
    let held = Floor {
        claim: Claim::Boundary,
        expected: Outcome::Unsupported {
            cut: None,
            dependency: "producer".to_owned(),
        },
        counts: Counts::default(),
        observation_sha256: String::new(),
        ..baseline.cases.first().unwrap().clone()
    };
    let boundary = with_first_floor(&baseline, held.clone());
    assert_eq!(boundary.validate_index(&snapshot), Ok(()));
    let passing = Floor {
        expected: Outcome::Pass,
        ..held
    };
    assert_eq!(
        with_first_floor(&baseline, passing).validate_index(&snapshot),
        Err(BaselineFault::InvalidClaim(id))
    );
}

fn with_first_floor(baseline: &Baseline, first: Floor) -> Baseline {
    Baseline {
        cases: std::iter::once(first)
            .chain(baseline.cases.iter().skip(1).cloned())
            .collect(),
        ..baseline.clone()
    }
}
