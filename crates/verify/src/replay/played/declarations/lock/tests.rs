use super::{Listed, Origin, PLAYED, Seeds};
use crate::replay::result::Outcome;

fn committed() -> (std::path::PathBuf, String) {
    let root = std::path::Path::new(super::super::super::TEST_REPOSITORY_ROOT);
    let text = std::fs::read_to_string(root.join(PLAYED)).unwrap();
    (root.to_path_buf(), text)
}

#[derive(Clone, Copy)]
enum Fault {
    UnknownRow,
    Longer,
    Shorter,
    PastAdjacentRows,
    LaterSeed,
    LaterLastFrame,
    OtherOrigin,
    NoDependency,
    LaterBoundary,
    CompletedAtRefusal,
}

impl core::fmt::Debug for Fault {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter.write_str(match self {
            Self::UnknownRow => "a row not in the lock",
            Self::Longer => "one more cut held",
            Self::Shorter => "one fewer cut held",
            Self::PastAdjacentRows => "an end past the rows played back to back",
            Self::LaterSeed => "the seed's frame one later",
            Self::LaterLastFrame => "the last frame held one later",
            Self::OtherOrigin => "power-on the other way",
            Self::NoDependency => "an unsupported outcome with no dependency",
            Self::LaterBoundary => "a boundary one cut late",
            Self::CompletedAtRefusal => "a completed outcome at an unsupported boundary",
        })
    }
}

impl Fault {
    fn plant(self, mut file: Listed, index: usize) -> Option<Listed> {
        let run = file.run.get_mut(index)?;
        match self {
            Self::UnknownRow => run.row = format!("{}-NONE", run.row),
            Self::Longer => shift(&mut run.held, 1)?,
            Self::Shorter => run.held = run.held.checked_sub(1)?,
            Self::PastAdjacentRows => shift(&mut run.end, 1_000_000)?,
            Self::LaterSeed => shift(&mut run.seed_frame, 1)?,
            Self::LaterLastFrame => {
                let [_, last] = run.frames.as_mut()?;
                shift(last, 1)?;
            }
            Self::OtherOrigin => run.origin = other_origin(run.origin),
            Self::NoDependency => unsupported_dependency(&mut run.outcome)?.clear(),
            Self::LaterBoundary => {
                let cut = boundary(&mut run.outcome)?;
                shift(cut, 1)?;
            }
            Self::CompletedAtRefusal => run.outcome = completed_refusal(&run.outcome)?,
        }
        Some(file)
    }
}

const fn other_origin(origin: Origin) -> Origin {
    match origin {
        Origin::PowerOn => Origin::Seeded,
        Origin::Seeded => Origin::PowerOn,
    }
}

const fn unsupported_dependency(outcome: &mut Outcome) -> Option<&mut String> {
    match outcome {
        Outcome::Unsupported { dependency, .. } => Some(dependency),
        Outcome::Difference { .. }
        | Outcome::CheckpointFailure { .. }
        | Outcome::DataFailure { .. }
        | Outcome::Pass => None,
    }
}

const fn completed_refusal(outcome: &Outcome) -> Option<Outcome> {
    match outcome {
        Outcome::Unsupported { .. } => Some(Outcome::Pass),
        Outcome::Difference { .. }
        | Outcome::CheckpointFailure { .. }
        | Outcome::DataFailure { .. }
        | Outcome::Pass => None,
    }
}

const fn boundary(outcome: &mut Outcome) -> Option<&mut u64> {
    match outcome {
        Outcome::Difference { cut, .. }
        | Outcome::CheckpointFailure { cut }
        | Outcome::Unsupported { cut: Some(cut), .. }
        | Outcome::DataFailure { cut: Some(cut), .. } => Some(cut),
        Outcome::Pass
        | Outcome::Unsupported { cut: None, .. }
        | Outcome::DataFailure { cut: None, .. } => None,
    }
}

fn faulted(text: &str, index: usize, fault: Fault) -> Option<Listed> {
    fault.plant(Listed::parse(text).unwrap(), index)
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
    for fault in [
        Fault::UnknownRow,
        Fault::Longer,
        Fault::Shorter,
        Fault::PastAdjacentRows,
        Fault::LaterSeed,
        Fault::LaterLastFrame,
        Fault::OtherOrigin,
        Fault::NoDependency,
        Fault::LaterBoundary,
        Fault::CompletedAtRefusal,
    ] {
        let planted: Vec<(usize, Listed)> = (0..count)
            .filter_map(|index| Some((index, faulted(&text, index, fault)?)))
            .collect();
        assert_ne!(planted.len(), 0, "{fault:?} fits no run");
        for (index, mutation) in planted {
            assert_eq!(listed(mutation).ok(), None, "run {index}: {fault:?}");
        }
    }
    let other = Listed {
        movie: String::from("100"),
        ..Listed::parse(&text).unwrap()
    };
    assert_eq!(listed(other).ok(), None, "listed(other) must be refused");
}
