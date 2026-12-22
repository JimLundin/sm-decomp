use super::{Listed, Listing, Origin, PLAYED, Seeds};
use crate::replay::result::Outcome;

fn committed() -> (std::path::PathBuf, String) {
    let root = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
    let text = std::fs::read_to_string(root.join(PLAYED)).unwrap();
    (root.to_path_buf(), text)
}

type Fault = fn(&mut Listing) -> Option<()>;

fn faulted(text: &str, index: usize, fault: Fault) -> Option<Listed> {
    let mut file = Listed::parse(text).unwrap();
    fault(file.run.get_mut(index)?)?;
    Some(file)
}

fn shift(value: &mut u64, by: u64) -> Option<()> {
    *value = value.checked_add(by)?;
    Some(())
}

#[test]
fn the_committed_runs_agree_with_the_lock() {
    let (root, text) = committed();
    let lock = super::lock(&root).unwrap();
    let mut seeds = Seeds::new(&root);
    let mut listed = |listed: Listed| super::listed(&lock, &mut seeds, &listed.validated()?, "any");
    let runs = super::runs(&root, &mut Seeds::new(&root), "any");
    assert_eq!(Listed::parse(&text).and_then(&mut listed), runs);
    assert!(
        matches!(&runs, Ok(loaded) if !loaded.is_empty()),
        "{runs:?}"
    );
    let count = Listed::parse(&text).unwrap().run.len();
    assert_eq!(runs.as_ref().map(Vec::len), Ok(count));
    let faults: [(&str, Fault); 10] = [
        ("a row not in the lock", |run| {
            run.row = format!("{}-NONE", run.row);
            Some(())
        }),
        ("one more cut held", |run| shift(&mut run.held, 1)),
        ("one fewer cut held", |run| {
            run.held = run.held.checked_sub(1)?;
            Some(())
        }),
        ("an end past the rows played back to back", |run| {
            shift(&mut run.end, 1_000_000)
        }),
        ("the seed's frame one later", |run| {
            shift(&mut run.seed_frame, 1)
        }),
        ("the last frame held one later", |run| {
            let [_, last] = run.frames.as_mut()?;
            shift(last, 1)
        }),
        ("power-on the other way", |run| {
            run.origin = match run.origin {
                Origin::PowerOn => Origin::Seeded,
                Origin::Seeded => Origin::PowerOn,
            };
            Some(())
        }),
        ("an unsupported outcome with no dependency", |run| {
            let Outcome::Unsupported { dependency, .. } = &mut run.outcome else {
                return None;
            };
            dependency.clear();
            Some(())
        }),
        ("a boundary one cut late", |run| match &mut run.outcome {
            Outcome::Difference { cut, .. }
            | Outcome::CheckpointFailure { cut }
            | Outcome::Unsupported { cut: Some(cut), .. }
            | Outcome::DataFailure { cut: Some(cut), .. } => shift(cut, 1),
            Outcome::Pass
            | Outcome::Unsupported { cut: None, .. }
            | Outcome::DataFailure { cut: None, .. } => None,
        }),
        ("a completed outcome at an unsupported boundary", |run| {
            if !matches!(run.outcome, Outcome::Unsupported { .. }) {
                return None;
            }
            run.outcome = Outcome::Pass;
            Some(())
        }),
    ];
    for (fault, plant) in faults {
        let planted: Vec<(usize, Listed)> = (0..count)
            .filter_map(|index| Some((index, faulted(&text, index, plant)?)))
            .collect();
        assert!(!planted.is_empty(), "{fault} fits no run");
        for (index, mutation) in planted {
            assert!(listed(mutation).is_err(), "run {index}: {fault}");
        }
    }
    let mut other = Listed::parse(&text).unwrap();
    other.movie = String::from("100");
    assert!(listed(other).is_err());
}
