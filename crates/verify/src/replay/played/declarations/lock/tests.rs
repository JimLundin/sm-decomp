use super::{Listed, Listing, Origin, PATH, Seeds};
use crate::replay::result::Outcome;

struct Committed {
    root: std::path::PathBuf,
    text: String,
}

fn committed() -> Committed {
    let repository = super::super::super::test_repository_root();
    let root = repository.as_path();
    let text = std::fs::read_to_string(root.join(PATH)).unwrap();
    Committed {
        root: root.to_path_buf(),
        text,
    }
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
    fn plant(self, file: Listed, index: usize) -> Option<Listed> {
        let _planted: &Listing = file.run.get(index)?;
        let run = file
            .run
            .into_iter()
            .enumerate()
            .map(|(at, listing)| self.planted_at(index, at, listing))
            .collect::<Option<Vec<Listing>>>()?;
        Some(Listed { run, ..file })
    }

    fn planted_at(self, index: usize, at: usize, run: Listing) -> Option<Listing> {
        if at == index {
            self.planted(run)
        } else {
            Some(run)
        }
    }

    fn planted(self, run: Listing) -> Option<Listing> {
        match self {
            Self::UnknownRow => Some(Listing {
                row: format!("{}-NONE", run.row),
                ..run
            }),
            Self::Longer => Some(Listing {
                held: run.held.checked_add(1)?,
                ..run
            }),
            Self::Shorter => Some(Listing {
                held: run.held.checked_sub(1)?,
                ..run
            }),
            Self::PastAdjacentRows => Some(Listing {
                end: run.end.checked_add(1_000_000)?,
                ..run
            }),
            Self::LaterSeed => Some(Listing {
                seed_frame: run.seed_frame.checked_add(1)?,
                ..run
            }),
            Self::LaterLastFrame => Some(Listing {
                frames: Some(later_last(run.frames?)?),
                ..run
            }),
            Self::OtherOrigin => Some(Listing {
                origin: other_origin(run.origin),
                ..run
            }),
            Self::NoDependency => Some(Listing {
                outcome: without_dependency(&run.outcome)?,
                ..run
            }),
            Self::LaterBoundary => Some(Listing {
                outcome: later_boundary(run.outcome)?,
                ..run
            }),
            Self::CompletedAtRefusal => Some(Listing {
                outcome: completed_refusal(&run.outcome)?,
                ..run
            }),
        }
    }
}

fn later_last([first, last]: [u64; 2]) -> Option<[u64; 2]> {
    Some([first, last.checked_add(1)?])
}

const fn other_origin(origin: Origin) -> Origin {
    match origin {
        Origin::PowerOn => Origin::Seeded,
        Origin::Seeded => Origin::PowerOn,
    }
}

fn without_dependency(outcome: &Outcome) -> Option<Outcome> {
    match outcome {
        &Outcome::Unsupported { cut, .. } => Some(Outcome::Unsupported {
            cut,
            dependency: String::new(),
        }),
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

fn later_boundary(outcome: Outcome) -> Option<Outcome> {
    match outcome {
        Outcome::Difference { cut, field } => Some(Outcome::Difference {
            cut: cut.checked_add(1)?,
            field,
        }),
        Outcome::CheckpointFailure { cut } => Some(Outcome::CheckpointFailure {
            cut: cut.checked_add(1)?,
        }),
        Outcome::Unsupported {
            cut: Some(cut),
            dependency,
        } => Some(Outcome::Unsupported {
            cut: Some(cut.checked_add(1)?),
            dependency,
        }),
        Outcome::DataFailure {
            cut: Some(cut),
            source,
        } => Some(Outcome::DataFailure {
            cut: Some(cut.checked_add(1)?),
            source,
        }),
        Outcome::Pass
        | Outcome::Unsupported { cut: None, .. }
        | Outcome::DataFailure { cut: None, .. } => None,
    }
}

struct Planted {
    index: usize,
    mutation: Listed,
}

fn planted(text: &str, index: usize, fault: Fault) -> Option<Planted> {
    faulted(text, index, fault).map(|mutation| Planted { index, mutation })
}

fn faulted(text: &str, index: usize, fault: Fault) -> Option<Listed> {
    fault.plant(Listed::parse(text).unwrap(), index)
}

fn check_listed(
    lock: &super::Lock,
    seeds: &mut Seeds,
    listed: Listed,
) -> Result<Vec<crate::lock::Run>, String> {
    super::listed(lock, seeds, &listed.validated()?, "any")
}

fn refuse_planted_faults(lock: &super::Lock, seeds: &mut Seeds, text: &str, count: usize) {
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
        let planted = Vec::from_iter((0..count).filter_map(|index| planted(text, index, fault)));
        assert_ne!(planted.len(), 0, "{fault:?} fits no run");
        for Planted { index, mutation } in planted {
            assert_eq!(
                check_listed(lock, seeds, mutation).ok(),
                None,
                "run {index}: {fault:?}"
            );
        }
    }
}

#[test]
fn the_committed_runs_agree_with_the_lock() {
    let Committed { root, text } = committed();
    let lock = super::lock(&root).unwrap();
    let mut seeds = Seeds::new(&root);
    let runs = super::runs(&root, &mut Seeds::new(&root), "any");
    assert_eq!(
        Listed::parse(&text).and_then(|listed| check_listed(&lock, &mut seeds, listed)),
        runs
    );
    assert_eq!(runs.as_ref().err(), None, "{runs:?}");
    assert_ne!(runs.as_ref().map(Vec::len), Ok(0), "{runs:?}");
    let count = Listed::parse(&text).unwrap().run.len();
    assert_eq!(runs.as_ref().map(Vec::len), Ok(count));
    refuse_planted_faults(&lock, &mut seeds, &text, count);
    let other = Listed {
        movie: String::from("100"),
        ..Listed::parse(&text).unwrap()
    };
    assert_eq!(
        check_listed(&lock, &mut seeds, other).ok(),
        None,
        "listed(other) must be refused"
    );
}
