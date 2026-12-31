mod admission;
mod appearance;
mod audio;
mod audio_projection;
#[cfg(test)]
mod authored_rooms;
pub mod baseline;
mod blackout;
#[cfg(test)]
mod block_program;
mod borrowed;
mod camera;
pub mod camera_reference;
mod cartridge;
#[cfg(test)]
pub(crate) use cartridge::pages::CartridgePages;
mod ceres;
mod colour_effects;
mod compare;
mod departure;
pub mod discovery;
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
mod light;
mod movement;
mod movement_touchdown;
mod music_request;
mod native_packets;
mod native_search;
mod ordinary;
mod plane;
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
pub(crate) mod seeds;
mod sender_offer;
mod shaft;
mod shaft_entry;
mod shot_drawing;
mod sprites;
pub mod touchdown_reference;
mod touched_cells;
mod weapons;
mod zebes;

use crate::cache::CacheError;
use compare::{CompareFault, Observation};
use game::state::video::BgMode;
use index::{Borrowed, Case, Start};
use result::{CaseResult, Outcome};
use std::path::{Path, PathBuf};

const MODE_BITS: u8 = 0x07;
const BG1_LARGE_TILES: u8 = 0x10;
const BG3_FRONT: u8 = 0x08;
struct BackgroundMode {
    bits: u8,
}

impl BackgroundMode {
    const fn read(BgMode(bits): BgMode) -> Self {
        Self { bits }
    }

    const fn code(self) -> u8 {
        self.bits & MODE_BITS
    }

    const fn has_small_bg1(self) -> bool {
        self.bits & BG1_LARGE_TILES == 0
    }

    const fn has_usual_bg3(self) -> bool {
        self.bits & BG3_FRONT == 0
    }
}

#[cfg(test)]
const REPLAY_INDEX_TEXT: &str = include_str!("../../../scenarios/replay/index.toml");

#[derive(Clone, Debug, Default)]
pub struct Sources {
    pub cache: PathBuf,
    pub bundle: PathBuf,
    pub rom: PathBuf,
    pub native: PathBuf,
    pub lock: PathBuf,
}

fn read_lock(sources: &Sources) -> Result<crate::lock::Lock, Outcome> {
    let text = std::fs::read_to_string(&sources.lock)
        .map_err(|_| data_failure(None, "record lock file"))?;
    crate::lock::Lock::parse(&text).map_err(|_| data_failure(None, "record lock schema"))
}

fn row_cache(sources: &Sources, row: &str, last: u64) -> Result<crate::cache::Cache, Outcome> {
    let lock = read_lock(sources)?;
    let locked_row = lock
        .row(&crate::lock::RowId(row.to_owned()))
        .ok_or_else(|| data_failure(None, "indexed lock row"))?;
    if last >= locked_row.frames.count() {
        Err(data_failure(Some(last), "comparison beyond locked row"))
    } else {
        crate::cache::Cache::open(&sources.cache, locked_row)
            .map_err(|error| cache_failure(None, &error))
    }
}

#[must_use]
pub fn run(case: &Case<Borrowed>, operations: &index::Operations, sources: &Sources) -> CaseResult {
    let mut receipt = runner::Receipt::default();
    let outcome = execute(case, operations, sources, &mut receipt);
    let result = match (outcome, receipt.counts.cuts) {
        (Err(failure), _) => failure,
        (Ok(()), 0) => data_failure(None, "empty comparison schedule"),
        (Ok(()), _) => Outcome::Pass,
    };
    let observation_sha256 = receipt.digest();
    CaseResult {
        id: case.id.clone(),
        kind: case.kind,
        row: case.row.clone(),
        start_cut: start_cut(case),
        end_cut: case.end.cut_inclusive,
        counts: receipt.counts,
        outcome: result,
        observation_sha256,
        limits: case.limits.clone(),
    }
}

fn execute(
    case: &Case<Borrowed>,
    operations: &index::Operations,
    sources: &Sources,
    receipt: &mut runner::Receipt,
) -> Result<(), Outcome> {
    case.validate(operations)
        .map_err(|_| data_failure(None, "case execution recipe"))?;
    match played::indexed::run_selected(case, sources, receipt) {
        Some(outcome) => outcome,
        None => unindexed(case, operations, sources, receipt),
    }
}

fn unindexed(
    case: &Case<Borrowed>,
    operations: &index::Operations,
    sources: &Sources,
    receipt: &mut runner::Receipt,
) -> Result<(), Outcome> {
    match case.inputs {
        index::InputProvider::ScopedGetawayInputs => played::getaway::run(case, sources, receipt),
        index::InputProvider::ScopedIntroDelivery => {
            played::intro::delivery::run(case, sources, receipt)
        }
        index::InputProvider::PlayedCeresInputs
        | index::InputProvider::Blackout
        | index::InputProvider::ScopedCeresFlyby
        | index::InputProvider::ScopedCeresWarning
        | index::InputProvider::PlayedShaftSound
        | index::InputProvider::PlayedRoomOutputs
        | index::InputProvider::PlayedShaftScroll
        | index::InputProvider::ScopedFightPicture
        | index::InputProvider::ShaftPictures
        | index::InputProvider::ScopedIntroInputs
        | index::InputProvider::IntroRoomJoin
        | index::InputProvider::FlashbackSegments
        | index::InputProvider::CinematicActorSegments
        | index::InputProvider::IntroMissileInputs
        | index::InputProvider::DiscoverySegments
        | index::InputProvider::LandingSiteTiming
        | index::InputProvider::FlightFinishedFrames
        | index::InputProvider::StationFinishedFrames
        | index::InputProvider::DepartureCuts
        | index::InputProvider::NativeSearchInputs
        | index::InputProvider::NativeTouchdownInputs
        | index::InputProvider::PrecedingCutMovement
        | index::InputProvider::PrecedingCutCamera
        | index::InputProvider::OrdinaryPowerLaunch
        | index::InputProvider::PrecedingWeaponsContact
        | index::InputProvider::ScopedShotDrawing
        | index::InputProvider::PrecedingCutAppearance
        | index::InputProvider::ObservedProgressEvents
        | index::InputProvider::Unavailable
        | index::InputProvider::SenderOffers
        | index::InputProvider::NativeFrameInputs => {
            runner::run(case, admission::admit(case, operations, sources)?, receipt)
        }
    }
}

const fn start_cut(case: &Case<Borrowed>) -> Option<u64> {
    match case.start {
        Start::CacheCut { frame } | Start::PlayedContinuation { frame, .. } => Some(frame),
        Start::NativeOpportunity { .. }
        | Start::NativeSeed { .. }
        | Start::NativeSenderOffer { .. }
        | Start::ConstructedSenderOffer { .. } => None,
    }
}

fn failure_text(fault: &impl std::fmt::Debug) -> String {
    format!("{fault:?}")
}

fn read_le_word(bytes: &[u8], at: usize) -> Option<u16> {
    let tail = bytes.get(at..)?;
    tail.first_chunk().copied().map(u16::from_le_bytes)
}

fn data_failure(cut: Option<u64>, source: &str) -> Outcome {
    Outcome::DataFailure {
        cut,
        source: source.to_owned(),
    }
}

fn sprite_refusal(cut: Option<u64>, refusal: game::production::sprite_budget::Refusal) -> Outcome {
    Outcome::Unsupported {
        cut,
        dependency: format!("sprite budget {}", failure_text(&refusal)),
    }
}

fn unencodable(cut: Option<u64>, button: game::exact::save_files::Unencodable) -> Outcome {
    Outcome::Unsupported {
        cut,
        dependency: format!("a save format word for {}", failure_text(&button)),
    }
}

fn cache_failure(cut: Option<u64>, error: &CacheError) -> Outcome {
    data_failure(cut, &error.to_string())
}

fn production_failure(cut: u64, fault: game::production::ProductionFault) -> Outcome {
    match fault {
        game::production::ProductionFault::Unsupported(dependency) => Outcome::Unsupported {
            cut: Some(cut),
            dependency: failure_text(&dependency),
        },
        game::production::ProductionFault::RoomLoad(load_fault) => Outcome::Unsupported {
            cut: Some(cut),
            dependency: format!("room loading {}", failure_text(&load_fault)),
        },
        game::production::ProductionFault::UnrecognizedBinding(control) => Outcome::Unsupported {
            cut: Some(cut),
            dependency: format!(
                "unrecognized controller binding for {}",
                failure_text(&control)
            ),
        },
        game::production::ProductionFault::WrongScope => {
            data_failure(Some(cut), "production input scope")
        }
        game::production::ProductionFault::Movement(player::movement::Unmoved::UnknownPose(_)) => {
            Outcome::Unsupported {
                cut: Some(cut),
                dependency: "movement pose capability".to_owned(),
            }
        }
        game::production::ProductionFault::Movement(player::movement::Unmoved::Refused(
            refused,
        )) => Outcome::Unsupported {
            cut: Some(cut),
            dependency: movement::refused(&refused),
        },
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

fn append_digest(bytes: &mut Vec<u8>, cut: u64, expected: &[Observation]) -> Result<(), Outcome> {
    bytes.extend(digest_bytes(cut, expected)?);
    Ok(())
}

fn digest_bytes(cut: u64, expected: &[Observation]) -> Result<Vec<u8>, Outcome> {
    let parts = expected
        .iter()
        .map(|observed| digest_part(cut, observed))
        .collect::<Result<Vec<Vec<u8>>, Outcome>>()?;
    Ok(cut
        .to_le_bytes()
        .into_iter()
        .chain(parts.into_iter().flatten())
        .collect())
}

fn digest_part(cut: u64, observed: &Observation) -> Result<Vec<u8>, Outcome> {
    Ok([
        u64::try_from(observed.field.len())
            .map_err(|_| data_failure(Some(cut), "digest field length"))?
            .to_le_bytes()
            .as_slice(),
        observed.field.as_bytes(),
        u64::try_from(observed.bytes.len())
            .map_err(|_| data_failure(Some(cut), "digest observation length"))?
            .to_le_bytes()
            .as_slice(),
        &observed.bytes,
    ]
    .concat())
}

pub fn read_index(path: &Path) -> Result<index::IndexSnapshot, index::IndexFault> {
    index::IndexSnapshot::read(path)
}

#[cfg(test)]
mod tests;

fn ring_span(
    first: usize,
    tail: usize,
    capacity: core::num::NonZeroUsize,
    stride: usize,
) -> impl Iterator<Item = usize> {
    let length = tail.strict_add(capacity.get()).strict_sub(first) % capacity;
    (0..length)
        .step_by(stride)
        .map(move |offset| first.strict_add(offset) % capacity)
}
