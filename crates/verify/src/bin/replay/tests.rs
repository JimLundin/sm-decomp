use super::{Borrowed, Case, CaseResult, Path, Shard, is_in_shard, receipt, replay, run};
use verify::replay::{baseline::Baseline, index::Start, result::Outcome};

fn reviewed(case: &Case<Borrowed>, baseline: &Baseline) -> CaseResult {
    let floor = baseline
        .cases
        .iter()
        .find(|floor| floor.id == case.id)
        .unwrap();
    CaseResult {
        id: case.id.clone(),
        kind: case.kind,
        row: case.row.clone(),
        start_cut: match case.start {
            Start::CacheCut { frame } | Start::PlayedContinuation { frame, .. } => Some(frame),
            Start::NativeOpportunity { .. }
            | Start::NativeSeed { .. }
            | Start::NativeSenderOffer { .. }
            | Start::ConstructedSenderOffer { .. } => None,
        },
        end_cut: case.end.cut_inclusive,
        counts: floor.counts.clone(),
        outcome: floor.expected.clone(),
        observation_sha256: floor.observation_sha256.clone(),
        limits: case.limits.clone(),
    }
}

#[test]
fn merged_shard_receipts_equal_the_unsharded_check() -> std::io::Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenarios/replay");
    let index_path = root.join("index.toml");
    let baseline_path = root.join("baseline.toml");
    let snapshot = replay::read_index(&index_path).unwrap();
    let baseline = Baseline::read(&baseline_path).unwrap();
    let cases = snapshot.index().select(&[], None, None).unwrap();
    let results = Vec::from_iter(cases.iter().map(|case| reviewed(case, &baseline)));
    let unsharded = unsharded_receipt(&snapshot, &baseline, &results);

    let scratch = std::env::temp_dir().join(format!("replay-merge-{}", std::process::id()));
    std::fs::create_dir(&scratch)?;
    let args = [
        merge_arguments(&index_path, &baseline_path),
        shard_receipts(&scratch, &results)?,
    ]
    .concat();
    let merged = run(&args);
    let (before_last_shard, _) = args
        .split_last_chunk::<2>()
        .expect("the last shard's receipt arguments");
    let without_last_shard = run(before_last_shard);
    remove_scratch(&scratch)?;

    assert_eq!(merged.unwrap(), unsharded);
    assert_eq!(
        without_last_shard.ok(),
        None,
        "without_last_shard must be refused"
    );
    Ok(())
}

fn merge_arguments(index_path: &Path, baseline_path: &Path) -> Vec<String> {
    Vec::from([
        "merge".to_owned(),
        index_path.to_string_lossy().into_owned(),
        "--all".to_owned(),
        "--baseline".to_owned(),
        baseline_path.to_string_lossy().into_owned(),
    ])
}

fn remove_scratch(scratch: &Path) -> std::io::Result<()> {
    match std::fs::remove_dir_all(scratch) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        outcome => outcome,
    }
}

fn unsharded_receipt(
    snapshot: &replay::index::IndexSnapshot,
    baseline: &Baseline,
    results: &[CaseResult],
) -> String {
    let summary = baseline.check(snapshot, results).unwrap();
    format!(
        "{}\n[baseline]\n{}",
        receipt(results).unwrap(),
        toml::to_string(&summary).unwrap()
    )
}

fn shard_receipts(scratch: &Path, results: &[CaseResult]) -> std::io::Result<Vec<String>> {
    [2, 0, 1]
        .into_iter()
        .map(|shard| shard_receipt(scratch, results, shard))
        .collect::<std::io::Result<Vec<[String; 2]>>>()
        .map(|receipts| receipts.concat())
}

fn shard_receipt(
    scratch: &Path,
    results: &[CaseResult],
    shard: usize,
) -> std::io::Result<[String; 2]> {
    let partition = Shard {
        part: shard,
        count: 3,
    };
    let part = Vec::from_iter(
        results
            .iter()
            .enumerate()
            .filter(|&(ordinal, _)| is_in_shard(ordinal, Some(partition)))
            .map(|(_, result)| result.clone()),
    );
    let path = scratch.join(format!("shard-{shard}.toml"));
    std::fs::write(&path, receipt(&part).unwrap())?;
    Ok(["--receipt".to_owned(), path.to_string_lossy().into_owned()])
}

#[derive(serde::Deserialize)]
struct Receipt {
    cases: Vec<CaseResult>,
    baseline: BoundarySummary,
}

#[derive(serde::Deserialize)]
struct BoundarySummary {
    #[serde(rename = "passed_cases")]
    passed: usize,
    #[serde(rename = "held_boundary_cases")]
    held_boundary: usize,
    #[serde(rename = "unsupported_cases")]
    unsupported: usize,
}

#[test]
fn check_selected_movie_preserves_the_reviewed_boundary() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenarios/replay");
    let baseline_path = root.join("baseline.toml");
    let id = "blocks/missing-requests";
    let args = [
        "check".to_owned(),
        root.join("index.toml").to_string_lossy().into_owned(),
        "--baseline".to_owned(),
        baseline_path.to_string_lossy().into_owned(),
        "--case".to_owned(),
        id.to_owned(),
    ];
    let output: Receipt = toml::from_str(&run(&args).unwrap()).unwrap();
    let [case] = output
        .cases
        .as_array::<1>()
        .expect("expected one selected receipt");
    let baseline = Baseline::read(&baseline_path).unwrap();
    let floor = baseline
        .cases
        .iter()
        .find(|floor| floor.id.as_str() == id)
        .unwrap();
    assert_eq!(case.id, floor.id);
    assert_eq!(
        case.outcome,
        Outcome::Unsupported {
            cut: None,
            dependency: "independent complete block seed and ordered reaction requests".to_owned(),
        }
    );
    assert_eq!(case.outcome, floor.expected);
    assert_eq!(case.counts, floor.counts);
    assert_eq!(case.observation_sha256, floor.observation_sha256);
    assert_eq!(output.baseline.passed, 0);
    assert_eq!(output.baseline.held_boundary, 1);
    assert_eq!(output.baseline.unsupported, 1);
}
