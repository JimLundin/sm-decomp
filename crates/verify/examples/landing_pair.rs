use oracle_record::NmiKind;
use serde::{Deserialize, Serialize, Serializer};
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
            row: row.id.0.clone(),
            start: row.start.to_string(),
            seed_record_sha256: row.seed_record.map(|pin| pin.to_string()),
            seed_words_sha256: row.seed_words.map(|pin| pin.to_string()),
            pads_sha256: row.pads.to_string(),
            frames: row.frames.0,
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

fn observe(source: &mut Source, cache: &mut Cache, server: Sha256) -> Result<(), Box<dyn Error>> {
    let recorder = cache.recorder();
    source.lsnes_sha256 = Some(recorder.lsnes.to_string());
    source.recorded_server_sha256 = Some(recorder.server.to_string());
    if recorder.server != server {
        source.failure = Some(Failure::RecorderServer);
        return Ok(());
    }

    let watched = cache.watched();
    let missing_watch: Vec<u32> = REQUIRED_WATCH
        .into_iter()
        .filter(|pc| !watched.contains(pc))
        .collect();
    source.watched = Some(watched.to_vec());
    let has_coverage = missing_watch.is_empty();
    source.missing_watch = Some(missing_watch);
    if !has_coverage {
        source.failure = Some(Failure::MissingWatch);
        return Ok(());
    }

    for (expected_cut, record) in (0..).zip(cache.records()) {
        let (cut, record) = record?;
        if cut.0 != expected_cut {
            source.failure = Some(Failure::CutCoverage);
            return Ok(());
        }
        source.checked_through_cut = Some(cut.0);
        if !record.hits.iter().any(|hit| hit.pc == UPRIGHT_ENTRY) {
            continue;
        }
        let landing = Landing {
            cut: cut.0,
            whole_pixel_x: SAMUS_X_POS.read(&record.wram)?,
            events: record
                .hits
                .iter()
                .map(|hit| hit.pc)
                .filter(|pc| REQUIRED_WATCH.contains(pc))
                .collect(),
            requested: Fact::from(record.nmi().map(|nmi| nmi.kind) == Some(NmiKind::Requested)),
        };
        source.failure = landing.failure(source.expected_cut);
        source.landing = Some(landing);
        return Ok(());
    }
    source.failure = Some(Failure::UprightEntryAbsent);
    Ok(())
}

#[derive(PartialEq, Eq)]
enum Fact {
    True,
    False,
}

impl From<bool> for Fact {
    fn from(observed: bool) -> Self {
        if observed { Self::True } else { Self::False }
    }
}

impl Serialize for Fact {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_bool(*self == Self::True)
    }
}

#[derive(Serialize)]
struct Landing {
    cut: u64,
    #[serde(skip_serializing)]
    whole_pixel_x: u16,
    events: Vec<u32>,
    requested: Fact,
}

impl Landing {
    fn failure(&self, expected_cut: u64) -> Option<Failure> {
        if self.events.contains(&HARD_OFFER) {
            Some(Failure::HardOffer)
        } else if self.events != ORDERED_EVENTS {
            Some(Failure::EventOrder)
        } else if self.requested == Fact::False {
            Some(Failure::CutNotRequested)
        } else if self.cut != expected_cut {
            Some(Failure::UnexpectedCut)
        } else {
            None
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
    known_case_reproduced: Fact,
    trajectory_diverged: Option<bool>,
    candidate_earlier: Option<bool>,
    landing_x_differs: Option<bool>,
    criterion_satisfied: Fact,
    first_failure: Option<Failure>,
    failure_side: Option<&'static str>,
    control: Source,
    candidate: Source,
}

fn compare(root: &Path, lock: &Lock, recipe: Recipe) -> Result<Receipt, Box<dyn Error>> {
    let row = |id| lock.row(&RowId(id)).ok_or("missing row");
    let control_row = row(recipe.control_row)?;
    let candidate_row = row(recipe.candidate_row)?;
    let mut control = Source::new(control_row, recipe.event.control_cut);
    let mut candidate = Source::new(candidate_row, recipe.event.candidate_cut);
    let canonical = recipe.event.predicate == PREDICATE
        && recipe.event.watch == REQUIRED_WATCH
        && recipe.event.sequence == ORDERED_EVENTS;

    if canonical {
        let server = lock.header.oracle.server;
        observe(&mut control, &mut Cache::open(root, control_row)?, server)?;
        observe(
            &mut candidate,
            &mut Cache::open(root, candidate_row)?,
            server,
        )?;
    }
    let same_start = control_row.start == candidate_row.start
        && control_row.seed_record == candidate_row.seed_record
        && control_row.seed_words == candidate_row.seed_words;
    let landings = control.landing.as_ref().zip(candidate.landing.as_ref());
    let candidate_earlier = landings
        .filter(|_| same_start)
        .map(|(control, candidate)| candidate.cut < control.cut);
    let landing_x_differs =
        landings.map(|(control, candidate)| candidate.whole_pixel_x != control.whole_pixel_x);
    let trajectory_diverged = landings.filter(|_| same_start).map(|(control, candidate)| {
        candidate.cut != control.cut || candidate.whole_pixel_x != control.whole_pixel_x
    });
    let (first_failure, failure_side) = if !canonical {
        (Some(Failure::PredicateDefinition), None)
    } else if let Some(failure) = control.failure {
        (Some(failure), Some("control"))
    } else if let Some(failure) = candidate.failure {
        (Some(failure), Some("candidate"))
    } else if !same_start {
        (Some(Failure::DifferentStart), None)
    } else if candidate_earlier != Some(true) {
        (Some(Failure::CandidateNotEarlier), None)
    } else if landing_x_differs != Some(true) {
        (Some(Failure::LandingXEqual), None)
    } else {
        (None, None)
    };
    let known_case_reproduced = canonical
        && control.failure.is_none()
        && recipe.case == KNOWN_CASE
        && control.expected_cut == KNOWN_CUT
        && known_row(control_row)?;
    Ok(Receipt {
        case: recipe.case,
        predicate: PREDICATE,
        declared_predicate: recipe.event.predicate,
        required_watch: REQUIRED_WATCH,
        required_sequence: ORDERED_EVENTS,
        oracle_server_sha256: lock.header.oracle.server.to_string(),
        known_case_reproduced: Fact::from(known_case_reproduced),
        trajectory_diverged,
        candidate_earlier,
        landing_x_differs,
        criterion_satisfied: Fact::from(first_failure.is_none()),
        first_failure,
        failure_side,
        control,
        candidate,
    })
}

fn known_row(control: &Row) -> Result<bool, Box<dyn Error>> {
    if control.id.0 != KNOWN_ROW {
        return Ok(false);
    }
    let stock = Lock::parse(include_str!("../../../scenarios/locks/lsnes.toml"))?;
    Ok(stock.row(&control.id) == Some(control))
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
    Ok(if receipt.criterion_satisfied == Fact::True {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}
