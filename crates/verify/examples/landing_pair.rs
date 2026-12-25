use oracle_record::{Cut, NmiKind};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::error::Error;
use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;
use verify::cache::Cache;
use verify::lock::{Lock, Row, RowId, Sha256};
use verify::source::SAMUS_X_POS;

const PREDICATE: &str = "first_upright_soft_touchdown_earlier_v1";
const UPRIGHT_ENTRY: u32 = 0x0091_f010;
const TOUCHDOWN_CUE: u32 = 0x0091_f046;
const SOFT_OFFER: u32 = 0x0091_f08f;
const HARD_OFFER: u32 = 0x0091_f09d;
const ORDERED_EVENTS: [u32; 3] = [UPRIGHT_ENTRY, TOUCHDOWN_CUE, SOFT_OFFER];
const REQUIRED_WATCH: [u32; 4] = [UPRIGHT_ENTRY, TOUCHDOWN_CUE, SOFT_OFFER, HARD_OFFER];
const KNOWN_CASE: &str = "movement/soft-touchdown-57";
const KNOWN_ROW: &str = "chain-any-0003-DFD7";
const KNOWN_CUT: u64 = 57;

#[derive(Deserialize)]
struct Recipe {
    case: String,
    control_row: String,
    candidate_row: String,
    event: Event,
}

#[derive(Deserialize)]
struct Event {
    predicate: String,
    watch: Vec<u32>,
    sequence: Vec<u32>,
    control_cut: u64,
    candidate_cut: u64,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
enum Failure {
    PredicateDefinition,
    RecorderServer,
    MissingWatch,
    CutCoverage,
    UprightEntryAbsent,
    HardOffer,
    EventOrder,
    CutNotRequested,
    UnexpectedCut,
    DifferentStart,
    CandidateNotEarlier,
    LandingXEqual,
}

#[derive(Serialize)]
struct Source {
    row: String,
    start: String,
    seed_record_sha256: Option<String>,
    seed_words_sha256: Option<String>,
    pads_sha256: String,
    frames: u64,
    expected_cut: u64,
    lsnes_sha256: Option<String>,
    recorded_server_sha256: Option<String>,
    watched: Option<Vec<u32>>,
    missing_watch: Option<Vec<u32>>,
    checked_through_cut: Option<u64>,
    landing: Option<Landing>,
    failure: Option<Failure>,
}

impl Source {
    fn new(row: &Row, expected_cut: u64) -> Self {
        Self {
            row: row.id.as_str().to_owned(),
            start: row.start.to_string(),
            seed_record_sha256: row.seed_record.map(|pin| pin.to_string()),
            seed_words_sha256: row.seed_words.map(|pin| pin.to_string()),
            pads_sha256: row.pads.to_string(),
            frames: row.frames.count(),
            expected_cut,
            lsnes_sha256: None,
            recorded_server_sha256: None,
            watched: None,
            missing_watch: None,
            checked_through_cut: None,
            landing: None,
            failure: None,
        }
    }
}

impl Source {
    fn observe(&mut self, cache: &mut Cache, server: Sha256) -> Result<(), Box<dyn Error>> {
        let recorder = cache.recorder();
        self.lsnes_sha256 = Some(recorder.lsnes.to_string());
        self.recorded_server_sha256 = Some(recorder.server.to_string());
        if recorder.server != server {
            self.failure = Some(Failure::RecorderServer);
            return Ok(());
        }

        let watched = cache.watched();
        let missing_watch: Vec<u32> = REQUIRED_WATCH
            .into_iter()
            .filter(|pc| !watched.contains(pc))
            .collect();
        self.watched = Some(watched.to_vec());
        if !self.missing_watch.insert(missing_watch).is_empty() {
            self.failure = Some(Failure::MissingWatch);
            return Ok(());
        }
        let LandingEvidence {
            checked_through_cut,
            landing,
            failure,
        } = scan_landing(cache, self.expected_cut)?;
        self.checked_through_cut = checked_through_cut;
        self.landing = landing;
        self.failure = failure;
        Ok(())
    }
}

struct LandingEvidence {
    checked_through_cut: Option<u64>,
    landing: Option<Landing>,
    failure: Option<Failure>,
}

fn scan_landing(
    cache: &mut Cache,
    expected_landing: u64,
) -> Result<LandingEvidence, Box<dyn Error>> {
    let mut checked_through_cut = None;
    for (expected_cut, record) in (0..).zip(cache.records()) {
        let (cut, observed) = record?;
        if cut != oracle_record::lock::Frame(expected_cut) {
            return Ok(LandingEvidence {
                checked_through_cut,
                landing: None,
                failure: Some(Failure::CutCoverage),
            });
        }
        checked_through_cut = Some(cut.0);
        if !observed.hits.iter().any(|hit| hit.pc == UPRIGHT_ENTRY) {
            continue;
        }
        let landing = Landing {
            cut: cut.0,
            whole_pixel_x: SAMUS_X_POS.read(&observed.wram)?,
            events: observed
                .hits
                .iter()
                .map(|hit| hit.pc)
                .filter(|pc| REQUIRED_WATCH.contains(pc))
                .collect(),
            completion: match observed.cut {
                Cut::NmiReturn(nmi) => match nmi.kind {
                    NmiKind::Requested => CutCompletion::RequestedNmi,
                    NmiKind::Overrun => CutCompletion::OverrunNmi,
                },
                Cut::VblankWithoutNmi => CutCompletion::VblankWithoutNmi,
                Cut::NmiStillRunning { .. } => CutCompletion::NmiStillRunning,
            },
        };
        return Ok(LandingEvidence {
            checked_through_cut,
            failure: landing.failure(expected_landing),
            landing: Some(landing),
        });
    }
    Ok(LandingEvidence {
        checked_through_cut,
        landing: None,
        failure: Some(Failure::UprightEntryAbsent),
    })
}

#[derive(PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum CutCompletion {
    RequestedNmi,
    OverrunNmi,
    VblankWithoutNmi,
    NmiStillRunning,
}

#[derive(Serialize)]
struct Landing {
    cut: u64,
    #[serde(skip_serializing)]
    whole_pixel_x: u16,
    events: Vec<u32>,
    completion: CutCompletion,
}

impl Landing {
    fn failure(&self, expected_cut: u64) -> Option<Failure> {
        if self.events.contains(&HARD_OFFER) {
            Some(Failure::HardOffer)
        } else if self.events != ORDERED_EVENTS {
            Some(Failure::EventOrder)
        } else if self.completion != CutCompletion::RequestedNmi {
            Some(Failure::CutNotRequested)
        } else if self.cut != expected_cut {
            Some(Failure::UnexpectedCut)
        } else {
            None
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum KnownCase {
    Reproduced,
    NotReproduced,
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum Trajectory {
    Diverged,
    Matched,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum CandidateTiming {
    Earlier,
    SameCut,
    Later,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum LandingX {
    Same,
    Different,
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum Criterion {
    Satisfied,
    Refused,
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum FailureSide {
    Control,
    Candidate,
}

enum ComparisonFailure {
    General(Failure),
    Control(Failure),
    Candidate(Failure),
}

impl ComparisonFailure {
    const fn reason(&self) -> Failure {
        let (&Self::General(reason) | &Self::Control(reason) | &Self::Candidate(reason)) = self;
        reason
    }

    const fn side(&self) -> Option<FailureSide> {
        match self {
            Self::General(_) => None,
            Self::Control(_) => Some(FailureSide::Control),
            Self::Candidate(_) => Some(FailureSide::Candidate),
        }
    }
}

#[derive(Serialize)]
struct Receipt {
    case: String,
    predicate: &'static str,
    declared_predicate: String,
    required_watch: [u32; 4],
    required_sequence: [u32; 3],
    oracle_server_sha256: String,
    known_case: KnownCase,
    trajectory: Option<Trajectory>,
    candidate_timing: Option<CandidateTiming>,
    landing_x: Option<LandingX>,
    criterion: Criterion,
    first_failure: Option<Failure>,
    failure_side: Option<FailureSide>,
    control: Source,
    candidate: Source,
}

fn compare(root: &Path, lock: &Lock, recipe: Recipe) -> Result<Receipt, Box<dyn Error>> {
    let row = |id| lock.row(&RowId(id)).ok_or("missing row");
    let control_row = row(recipe.control_row)?;
    let candidate_row = row(recipe.candidate_row)?;
    let mut control = Source::new(control_row, recipe.event.control_cut);
    let mut candidate = Source::new(candidate_row, recipe.event.candidate_cut);
    let definition_failure = if recipe.event.predicate == PREDICATE
        && recipe.event.watch == REQUIRED_WATCH
        && recipe.event.sequence == ORDERED_EVENTS
    {
        None
    } else {
        Some(Failure::PredicateDefinition)
    };

    if definition_failure.is_none() {
        let server = lock.header.oracle.server;
        control.observe(&mut Cache::open(root, control_row)?, server)?;
        candidate.observe(&mut Cache::open(root, candidate_row)?, server)?;
    }
    let start_failure = if control_row.start == candidate_row.start
        && control_row.seed_record == candidate_row.seed_record
        && control_row.seed_words == candidate_row.seed_words
    {
        None
    } else {
        Some(Failure::DifferentStart)
    };
    let landings = control.landing.as_ref().zip(candidate.landing.as_ref());
    let candidate_timing =
        landings
            .filter(|_| start_failure.is_none())
            .map(|(reference, trial)| match trial.cut.cmp(&reference.cut) {
                Ordering::Less => CandidateTiming::Earlier,
                Ordering::Equal => CandidateTiming::SameCut,
                Ordering::Greater => CandidateTiming::Later,
            });
    let landing_x = landings.map(|(reference, trial)| {
        if trial.whole_pixel_x == reference.whole_pixel_x {
            LandingX::Same
        } else {
            LandingX::Different
        }
    });
    let trajectory = candidate_timing
        .zip(landing_x)
        .map(|comparison| match comparison {
            (CandidateTiming::SameCut, LandingX::Same) => Trajectory::Matched,
            _ => Trajectory::Diverged,
        });
    let failure = match (
        definition_failure,
        control.failure,
        candidate.failure,
        start_failure,
    ) {
        (Some(reason), _, _, _) | (None, None, None, Some(reason)) => {
            Some(ComparisonFailure::General(reason))
        }
        (None, Some(reason), _, _) => Some(ComparisonFailure::Control(reason)),
        (None, None, Some(reason), _) => Some(ComparisonFailure::Candidate(reason)),
        (None, None, None, None) => match (candidate_timing, landing_x) {
            (Some(CandidateTiming::Earlier), Some(LandingX::Different)) => None,
            (Some(CandidateTiming::Earlier), Some(LandingX::Same) | None) => {
                Some(ComparisonFailure::General(Failure::LandingXEqual))
            }
            (Some(CandidateTiming::SameCut | CandidateTiming::Later) | None, _) => {
                Some(ComparisonFailure::General(Failure::CandidateNotEarlier))
            }
        },
    };
    let known_case = if definition_failure.is_none()
        && control.failure.is_none()
        && recipe.case == KNOWN_CASE
        && control.expected_cut == KNOWN_CUT
    {
        check_reproduction(control_row)?
    } else {
        KnownCase::NotReproduced
    };
    let criterion = match failure {
        None => Criterion::Satisfied,
        Some(_) => Criterion::Refused,
    };
    Ok(Receipt {
        case: recipe.case,
        predicate: PREDICATE,
        declared_predicate: recipe.event.predicate,
        required_watch: REQUIRED_WATCH,
        required_sequence: ORDERED_EVENTS,
        oracle_server_sha256: lock.header.oracle.server.to_string(),
        known_case,
        trajectory,
        candidate_timing,
        landing_x,
        criterion,
        first_failure: failure.as_ref().map(ComparisonFailure::reason),
        failure_side: failure.as_ref().and_then(ComparisonFailure::side),
        control,
        candidate,
    })
}

fn check_reproduction(control: &Row) -> Result<KnownCase, Box<dyn Error>> {
    const LSNES_LOCK_TEXT: &str = include_str!("../../../scenarios/locks/lsnes.toml");
    if control.id.as_str() != KNOWN_ROW {
        return Ok(KnownCase::NotReproduced);
    }
    let stock = Lock::parse(LSNES_LOCK_TEXT)?;
    Ok(if stock.row(&control.id) == Some(control) {
        KnownCase::Reproduced
    } else {
        KnownCase::NotReproduced
    })
}

fn main() -> Result<ExitCode, Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let recipe = toml::from_str(&std::fs::read_to_string(
        args.next().ok_or("missing recipe")?,
    )?)?;
    let lock = Lock::read(Path::new(&args.next().ok_or("missing lock")?))?;
    let root = args.next().ok_or("missing cache")?;
    let receipt = compare(Path::new(&root), &lock, recipe)?;
    io::stdout()
        .lock()
        .write_all(toml::to_string_pretty(&receipt)?.as_bytes())?;
    Ok(if matches!(receipt.criterion, Criterion::Satisfied) {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}
