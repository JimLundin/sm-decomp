//! One indexed acceptance runner over production-owned state and independent observations.

mod admission;
mod appearance;
mod audio;
mod audio_projection;
pub mod baseline;
mod blackout;
mod borrowed;
mod camera;
mod ceres;
mod colour_effects;
mod compare;
mod connected;
mod departure;
mod discovery;
mod early_map;
mod explosion;
mod flashback;
mod health_tail;
mod hud;
pub mod index;
mod intro_missiles;
mod intro_rooms;
mod intro_sources;
mod landing_site;
mod movement;
mod movement_touchdown;
mod native_packets;
mod native_search;
mod playback;
pub mod played;
mod progress;
mod readers;
mod recorded;
pub mod result;
mod ridley;
#[cfg(test)]
mod ridley_warning_art;
mod ridley_warning_native;
mod runner;
mod save_files;
mod sender_offer;
mod shaft;
mod shaft_entry;
mod shot_drawing;
mod touched_cells;
mod weapons;
mod zebes;

use crate::cache::CacheError;
use compare::{CompareFault, Observation};
use index::{Case, Start};
use result::{CaseResult, Outcome};
use std::path::{Path, PathBuf};

/// Local and CI supply the same paths; selected cases read only their required pinned data.
#[derive(Clone, Debug, Default)]
pub struct Sources {
    /// Pinned record cache directory.
    pub cache: PathBuf,
    /// Original input bundle directory.
    pub bundle: PathBuf,
    /// Player ROM path, checked by its importer.
    pub rom: PathBuf,
    /// Hash-pinned compact native fixture directory.
    pub native: PathBuf,
    /// Oracle lock path used to validate selected records.
    pub lock: PathBuf,
}

fn read_lock(sources: &Sources) -> Result<crate::lock::Lock, Outcome> {
    let text = std::fs::read_to_string(&sources.lock)
        .map_err(|_| data_failure(None, "record lock file"))?;
    crate::lock::Lock::parse(&text).map_err(|_| data_failure(None, "record lock schema"))
}

fn row_cache(sources: &Sources, row: &str, last: u64) -> Result<crate::cache::Cache, Outcome> {
    let lock = read_lock(sources)?;
    let row = lock
        .row(&crate::lock::RowId(row.to_owned()))
        .ok_or_else(|| data_failure(None, "indexed lock row"))?;
    if last >= row.frames.0 {
        return Err(data_failure(Some(last), "comparison beyond locked row"));
    }
    crate::cache::Cache::open(&sources.cache, row).map_err(cache_failure(None))
}

/// Admit and replay one case through production with carried selected state.
#[must_use]
pub fn run(case: &Case, sources: &Sources) -> CaseResult {
    let mut receipt = runner::Receipt::default();
    let outcome = case
        .validate()
        .map_err(|_| data_failure(None, "case execution recipe"))
        .and_then(|()| {
            if let Some(outcome) = played::indexed::run_selected(case, sources, &mut receipt) {
                outcome
            } else if case.inputs == index::InputProvider::ScopedGetawayInputs {
                played::getaway::run(case, sources, &mut receipt)
            } else if case.inputs == index::InputProvider::ScopedIntroDeliveryInputs {
                played::intro::delivery::run(case, sources, &mut receipt)
            } else {
                let admitted = admission::admit(case, sources)?;
                runner::run(case, admitted, &mut receipt)
            }
        });
    let outcome = match outcome {
        Err(outcome) => outcome,
        Ok(()) if receipt.counts.cuts == 0 => data_failure(None, "empty comparison schedule"),
        Ok(()) => Outcome::Pass,
    };
    let observation_sha256 = receipt.digest();
    CaseResult {
        id: case.id.clone(),
        kind: case.kind,
        row: case.row.clone(),
        start_cut: match case.start {
            Start::CacheCut { frame }
            | Start::NativeRecord { frame, .. }
            | Start::PlayedContinuation { frame, .. } => Some(frame),
            Start::NativeOpportunity { .. }
            | Start::NativeSeed { .. }
            | Start::NativeSenderOffer { .. }
            | Start::ConstructedSenderOffer { .. } => None,
        },
        end_cut: case.end.cut_inclusive,
        counts: receipt.counts,
        outcome,
        observation_sha256,
        limits: case.limits.clone(),
    }
}

fn data_failure(cut: Option<u64>, source: &str) -> Outcome {
    Outcome::DataFailure {
        cut,
        source: source.to_owned(),
    }
}

/// A draw the sprite budget refuses at `cut`, a held boundary.
fn sprite_refusal(
    cut: Option<u64>,
) -> impl FnOnce(game::production::sprite_budget::Refusal) -> Outcome {
    move |refusal| Outcome::Unsupported {
        cut,
        dependency: format!("sprite budget {refusal:?}"),
    }
}

/// A binding at `cut` the save format has no word for, a held boundary.
fn unencodable(cut: Option<u64>) -> impl FnOnce(game::exact::save_files::Unencodable) -> Outcome {
    move |button| Outcome::Unsupported {
        cut,
        dependency: format!("a save format word for {button:?}"),
    }
}

/// A row's cache that can't be read at `cut`, as its [`CacheError`] says.
fn cache_failure(cut: Option<u64>) -> impl FnOnce(CacheError) -> Outcome {
    move |error| data_failure(cut, &error.to_string())
}

fn production_failure(cut: u64, fault: game::production::ProductionFault) -> Outcome {
    match fault {
        game::production::ProductionFault::Connected(fault) => Outcome::Unsupported {
            cut: Some(cut),
            dependency: format!("connected ordinary {fault:?}"),
        },
        game::production::ProductionFault::Unsupported(dependency) => Outcome::Unsupported {
            cut: Some(cut),
            dependency: format!("{dependency:?}"),
        },
        game::production::ProductionFault::RoomLoad(fault) => Outcome::Unsupported {
            cut: Some(cut),
            dependency: format!("room loading {fault:?}"),
        },
        game::production::ProductionFault::WrongScope => {
            data_failure(Some(cut), "production input scope")
        }
        game::production::ProductionFault::Movement(samus_movement::Unmoved::UnknownPose(_)) => {
            Outcome::Unsupported {
                cut: Some(cut),
                dependency: "movement pose capability".to_owned(),
            }
        }
        game::production::ProductionFault::Movement(samus_movement::Unmoved::Refused(refused)) => {
            Outcome::Unsupported {
                cut: Some(cut),
                dependency: movement::refused(&refused),
            }
        }
        game::production::ProductionFault::Weapons(_) => Outcome::Unsupported {
            cut: Some(cut),
            dependency: "ordinary weapons update capability".to_owned(),
        },
        game::production::ProductionFault::Appearance(_) => Outcome::Unsupported {
            cut: Some(cut),
            dependency: "appearance clip capability".to_owned(),
        },
    }
}

fn compared(cut: u64, expected: &[Observation], actual: &[Observation]) -> Result<(), Outcome> {
    compare::compare(expected, actual).map_err(|fault| match fault {
        CompareFault::Difference(field) => Outcome::Difference { cut, field },
        CompareFault::MissingActual(field) => {
            data_failure(Some(cut), &format!("missing actual {field}"))
        }
        CompareFault::DuplicateField(field) => {
            data_failure(Some(cut), &format!("duplicate field {field}"))
        }
        CompareFault::EmptyExpected => data_failure(Some(cut), "empty expected observation"),
    })
}

fn append_digest(bytes: &mut Vec<u8>, cut: u64, expected: &[Observation]) {
    bytes.extend_from_slice(&cut.to_le_bytes());
    for observed in expected {
        bytes.extend_from_slice(
            &u64::try_from(observed.field.len())
                .unwrap_or(u64::MAX)
                .to_le_bytes(),
        );
        bytes.extend_from_slice(observed.field.as_bytes());
        bytes.extend_from_slice(
            &u64::try_from(observed.bytes.len())
                .unwrap_or(u64::MAX)
                .to_le_bytes(),
        );
        bytes.extend_from_slice(&observed.bytes);
    }
}

/// Read a complete strict case index.
///
/// # Errors
/// Missing, malformed and empty indices are rejected.
pub fn read_index(path: &Path) -> Result<index::IndexSnapshot, index::IndexFault> {
    index::IndexSnapshot::read(path)
}

#[cfg(test)]
mod tests;
