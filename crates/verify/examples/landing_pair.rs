use oracle_record::{Cut, FrameRecord, NmiKind};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::io::{self, Write};
use std::ops::ControlFlow;
use std::path::Path;
use std::process::ExitCode;
use verify::DecodeError;
use verify::cache::{Cache, CacheError};
use verify::lock::{Lock, LockError, Row, RowId, Sha256};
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

enum Fault {
    Missing(Argument),
    MissingRow,
    Cache(CacheError),
    Decode(DecodeError),
    Lock(String),
    StockLock(LockError),
    Read(io::Error),
    Recipe(toml::de::Error),
    Receipt(toml::ser::Error),
    Output(io::Error),
}

#[derive(Debug)]
enum Argument {
    Recipe,
    Lock,
    Cache,
}

impl std::fmt::Debug for Fault {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Missing(argument) => write!(formatter, "missing {argument:?}"),
            Self::MissingRow => formatter.write_str("missing row"),
            Self::Cache(error) => write!(formatter, "{error:?}"),
            Self::Decode(error) => write!(formatter, "{error:?}"),
            Self::Lock(message) => formatter.write_str(message),
            Self::StockLock(error) => write!(formatter, "{error:?}"),
            Self::Read(error) | Self::Output(error) => write!(formatter, "{error}"),
            Self::Recipe(error) => write!(formatter, "{error}"),
            Self::Receipt(error) => write!(formatter, "{error}"),
        }
    }
}

impl Source {
    fn observe_row(&mut self, root: &Path, row: &Row, server: Sha256) -> Result<(), Fault> {
        self.observe(&mut Cache::open(root, row).map_err(Fault::Cache)?, server)
    }

    fn observe(&mut self, cache: &mut Cache, server: Sha256) -> Result<(), Fault> {
        let recorder = cache.recorder();
        self.lsnes_sha256 = Some(recorder.lsnes.to_string());
        self.recorded_server_sha256 = Some(recorder.server.to_string());
        if recorder.server == server {
            self.observe_watch(cache)
        } else {
            self.failure = Some(Failure::RecorderServer);
            Ok(())
        }
    }

    fn observe_watch(&mut self, cache: &mut Cache) -> Result<(), Fault> {
        let watched = cache.watched();
        let missing_watch: Vec<u32> = REQUIRED_WATCH
            .into_iter()
            .filter(|pc| !watched.contains(pc))
            .collect();
        self.watched = Some(watched.to_vec());
        if self.missing_watch.insert(missing_watch).is_empty() {
            let LandingEvidence {
                checked_through_cut,
                landing,
                failure,
            } = scan_landing(cache, self.expected_cut)?;
            self.checked_through_cut = checked_through_cut;
            self.landing = landing;
            self.failure = failure;
        } else {
            self.failure = Some(Failure::MissingWatch);
        }
        Ok(())
    }
}

struct LandingEvidence {
    checked_through_cut: Option<u64>,
    landing: Option<Landing>,
    failure: Option<Failure>,
}

enum ScanStep {
    Checked(u64),
    Ended(LandingEvidence),
}

fn scan_landing(cache: &mut Cache, landing_cut: u64) -> Result<LandingEvidence, Fault> {
    let scanned = cache
        .records()
        .try_fold(None, |seen, record| scan_flow(seen, record, landing_cut));
    match scanned {
        ControlFlow::Break(ScanEnd::Evidence(evidence)) => Ok(evidence),
        ControlFlow::Break(ScanEnd::Cache(fault)) => Err(Fault::Cache(fault)),
        ControlFlow::Break(ScanEnd::Decode(fault)) => Err(Fault::Decode(fault)),
        ControlFlow::Continue(checked_through_cut) => Ok(LandingEvidence {
            checked_through_cut,
            landing: None,
            failure: Some(Failure::UprightEntryAbsent),
        }),
    }
}

enum ScanEnd {
    Evidence(LandingEvidence),
    Cache(CacheError),
    Decode(DecodeError),
}

fn scan_flow(
    checked: Option<u64>,
    record: Result<FrameRecord, CacheError>,
    expected_landing: u64,
) -> ControlFlow<ScanEnd, Option<u64>> {
    match record.map(|observed| scan_step(checked, &observed, expected_landing)) {
        Err(fault) => ControlFlow::Break(ScanEnd::Cache(fault)),
        Ok(Err(fault)) => ControlFlow::Break(ScanEnd::Decode(fault)),
        Ok(Ok(ScanStep::Checked(cut))) => ControlFlow::Continue(Some(cut)),
        Ok(Ok(ScanStep::Ended(evidence))) => ControlFlow::Break(ScanEnd::Evidence(evidence)),
    }
}

fn scan_step(
    checked: Option<u64>,
    observed: &FrameRecord,
    expected_landing: u64,
) -> Result<ScanStep, DecodeError> {
    let cut = observed.index;
    let expected_cut = match checked {
        Some(previous) => previous.strict_add(1),
        None => 0,
    };
    if cut == expected_cut {
        reached(cut, observed, expected_landing)
    } else {
        Ok(ScanStep::Ended(LandingEvidence {
            checked_through_cut: checked,
            landing: None,
            failure: Some(Failure::CutCoverage),
        }))
    }
}

fn reached(
    cut: u64,
    observed: &FrameRecord,
    expected_landing: u64,
) -> Result<ScanStep, DecodeError> {
    if observed.hits.iter().any(|hit| hit.pc == UPRIGHT_ENTRY) {
        let landing = Landing {
            cut,
            whole_pixel_x: SAMUS_X_POS.read(&observed.wram)?,
            events: observed
                .hits
                .iter()
                .map(|hit| hit.pc)
                .filter(|pc| REQUIRED_WATCH.contains(pc))
                .collect(),
            completion: completion(observed.cut),
        };
        Ok(ScanStep::Ended(LandingEvidence {
            checked_through_cut: Some(cut),
            failure: landing.failure(expected_landing),
            landing: Some(landing),
        }))
    } else {
        Ok(ScanStep::Checked(cut))
    }
}

const fn completion(cut: Cut) -> CutCompletion {
    match cut {
        Cut::NmiReturn(nmi) => match nmi.kind {
            NmiKind::Requested => CutCompletion::RequestedNmi,
            NmiKind::Overrun => CutCompletion::OverrunNmi,
        },
        Cut::VblankWithoutNmi => CutCompletion::VblankWithoutNmi,
        Cut::NmiStillRunning { .. } => CutCompletion::NmiStillRunning,
    }
}

#[derive(PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum CutCompletion {
    RequestedNmi,
    OverrunNmi,
    VblankWithoutNmi,
    NmiStillRunning,
}

struct Landing {
    cut: u64,
    whole_pixel_x: u16,
    events: Vec<u32>,
    completion: CutCompletion,
}

#[derive(Serialize)]
struct LandingWire<'landing> {
    cut: u64,
    events: &'landing [u32],
    completion: &'landing CutCompletion,
}

impl Serialize for Landing {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        LandingWire {
            cut: self.cut,
            events: &self.events,
            completion: &self.completion,
        }
        .serialize(serializer)
    }
}

impl Landing {
    fn failure(&self, expected_cut: u64) -> Option<Failure> {
        self.hard_offer()
            .or_else(|| self.event_order())
            .or_else(|| self.cut_request())
            .or_else(|| self.cut_mismatch(expected_cut))
    }

    fn hard_offer(&self) -> Option<Failure> {
        if self.events.contains(&HARD_OFFER) {
            Some(Failure::HardOffer)
        } else {
            None
        }
    }

    fn event_order(&self) -> Option<Failure> {
        if self.events == ORDERED_EVENTS {
            None
        } else {
            Some(Failure::EventOrder)
        }
    }

    fn cut_request(&self) -> Option<Failure> {
        if self.completion == CutCompletion::RequestedNmi {
            None
        } else {
            Some(Failure::CutNotRequested)
        }
    }

    const fn cut_mismatch(&self, expected_cut: u64) -> Option<Failure> {
        if self.cut == expected_cut {
            None
        } else {
            Some(Failure::UnexpectedCut)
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
    predicate: String,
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

fn compare(root: &Path, lock: &Lock, recipe: Recipe) -> Result<Receipt, Fault> {
    let row = |id| lock.row(&RowId(id)).ok_or(Fault::MissingRow);
    let control_row = row(recipe.control_row.clone())?;
    let candidate_row = row(recipe.candidate_row.clone())?;
    let mut control = Source::new(control_row, recipe.event.control_cut);
    let mut candidate = Source::new(candidate_row, recipe.event.candidate_cut);
    let definition_failure = definition_failure(&recipe.event);

    if definition_failure.is_none() {
        let server = lock.header.oracle.server;
        control.observe_row(root, control_row, server)?;
        candidate.observe_row(root, candidate_row, server)?;
    }
    let start_failure = start_failure(control_row, candidate_row);
    let known_case = if definition_failure.is_none()
        && control.failure.is_none()
        && recipe.case == KNOWN_CASE
        && control.expected_cut == KNOWN_CUT
    {
        check_reproduction(control_row)?
    } else {
        KnownCase::NotReproduced
    };
    Ok(receipt(
        Judged {
            recipe,
            server: lock.header.oracle.server,
            definition_failure,
            start_failure,
            known_case,
        },
        control,
        candidate,
    ))
}

struct Judged {
    recipe: Recipe,
    server: Sha256,
    definition_failure: Option<Failure>,
    start_failure: Option<Failure>,
    known_case: KnownCase,
}

fn receipt(judged: Judged, control: Source, candidate: Source) -> Receipt {
    let landings = control.landing.as_ref().zip(candidate.landing.as_ref());
    let candidate_timing = landings
        .filter(|_| judged.start_failure.is_none())
        .map(|(reference, trial)| candidate_timing(reference, trial));
    let landing_x = landings.map(|(reference, trial)| landing_x(reference, trial));
    let failure = first_failure(
        [
            judged.definition_failure,
            control.failure,
            candidate.failure,
            judged.start_failure,
        ],
        candidate_timing,
        landing_x,
    );
    Receipt {
        case: judged.recipe.case,
        predicate: PREDICATE.to_owned(),
        declared_predicate: judged.recipe.event.predicate,
        required_watch: REQUIRED_WATCH,
        required_sequence: ORDERED_EVENTS,
        oracle_server_sha256: judged.server.to_string(),
        known_case: judged.known_case,
        trajectory: candidate_timing
            .zip(landing_x)
            .map(|(timing, x)| trajectory(timing, x)),
        candidate_timing,
        landing_x,
        criterion: match failure {
            None => Criterion::Satisfied,
            Some(_) => Criterion::Refused,
        },
        first_failure: failure.as_ref().map(ComparisonFailure::reason),
        failure_side: failure.as_ref().and_then(ComparisonFailure::side),
        control,
        candidate,
    }
}

fn candidate_timing(reference: &Landing, trial: &Landing) -> CandidateTiming {
    match trial.cut.cmp(&reference.cut) {
        Ordering::Less => CandidateTiming::Earlier,
        Ordering::Equal => CandidateTiming::SameCut,
        Ordering::Greater => CandidateTiming::Later,
    }
}

const fn trajectory(timing: CandidateTiming, x: LandingX) -> Trajectory {
    match (timing, x) {
        (CandidateTiming::SameCut, LandingX::Same) => Trajectory::Matched,
        _ => Trajectory::Diverged,
    }
}

const fn first_failure(
    failures: [Option<Failure>; 4],
    candidate_timing: Option<CandidateTiming>,
    landing_x: Option<LandingX>,
) -> Option<ComparisonFailure> {
    match failures {
        [Some(reason), _, _, _] | [None, None, None, Some(reason)] => {
            Some(ComparisonFailure::General(reason))
        }
        [None, Some(reason), _, _] => Some(ComparisonFailure::Control(reason)),
        [None, None, Some(reason), _] => Some(ComparisonFailure::Candidate(reason)),
        [None, None, None, None] => match (candidate_timing, landing_x) {
            (Some(CandidateTiming::Earlier), Some(LandingX::Different)) => None,
            (Some(CandidateTiming::Earlier), Some(LandingX::Same) | None) => {
                Some(ComparisonFailure::General(Failure::LandingXEqual))
            }
            (Some(CandidateTiming::SameCut | CandidateTiming::Later) | None, _) => {
                Some(ComparisonFailure::General(Failure::CandidateNotEarlier))
            }
        },
    }
}

fn definition_failure(event: &Event) -> Option<Failure> {
    if event.predicate == PREDICATE
        && event.watch == REQUIRED_WATCH
        && event.sequence == ORDERED_EVENTS
    {
        None
    } else {
        Some(Failure::PredicateDefinition)
    }
}

fn start_failure(control: &Row, candidate: &Row) -> Option<Failure> {
    if control.start == candidate.start
        && control.seed_record == candidate.seed_record
        && control.seed_words == candidate.seed_words
    {
        None
    } else {
        Some(Failure::DifferentStart)
    }
}

const fn landing_x(reference: &Landing, trial: &Landing) -> LandingX {
    if trial.whole_pixel_x == reference.whole_pixel_x {
        LandingX::Same
    } else {
        LandingX::Different
    }
}

fn check_reproduction(control: &Row) -> Result<KnownCase, Fault> {
    if control.id.as_str() == KNOWN_ROW {
        stock_reproduction(control)
    } else {
        Ok(KnownCase::NotReproduced)
    }
}

fn stock_reproduction(control: &Row) -> Result<KnownCase, Fault> {
    const LSNES_LOCK_TEXT: &str = include_str!("../../../scenarios/locks/lsnes.toml");
    let stock = Lock::parse(LSNES_LOCK_TEXT).map_err(Fault::StockLock)?;
    Ok(if stock.row(&control.id) == Some(control) {
        KnownCase::Reproduced
    } else {
        KnownCase::NotReproduced
    })
}

fn main() -> Result<ExitCode, Fault> {
    let mut args = std::env::args().skip(1);
    let recipe_path = args.next().ok_or(Fault::Missing(Argument::Recipe))?;
    let recipe_text = std::fs::read_to_string(recipe_path).map_err(Fault::Read)?;
    let recipe = toml::from_str(&recipe_text).map_err(Fault::Recipe)?;
    let lock_path = args.next().ok_or(Fault::Missing(Argument::Lock))?;
    let lock = Lock::read(Path::new(&lock_path)).map_err(Fault::Lock)?;
    let root = args.next().ok_or(Fault::Missing(Argument::Cache))?;
    let receipt = compare(Path::new(&root), &lock, recipe)?;
    let text = toml::to_string_pretty(&receipt).map_err(Fault::Receipt)?;
    io::stdout()
        .lock()
        .write_all(text.as_bytes())
        .map_err(Fault::Output)?;
    Ok(if matches!(receipt.criterion, Criterion::Satisfied) {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}
