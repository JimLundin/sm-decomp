use oracle_record::cache::{Cache, CacheError};
use oracle_record::lock::{Frame, Lock, RowId};
use oracle_record::{FrameRecord, codec, lsnes};
use std::io::Write;
use std::path::Path;

enum Fault {
    Lock(String),
    Refused(Refusal),
    Cache(CacheError),
    Codec(codec::CodecError),
    Number(std::num::ParseIntError),
    Count(std::num::TryFromIntError),
    Read(std::io::Error),
    Predecessor(lsnes::RawError),
    Output(std::io::Error),
    Differs(String),
}

#[derive(Clone, Copy)]
enum Refusal {
    Usage,
    CandidateOption,
    MissingRow,
    WatchOrRecorderDiffers,
    NoPredecessorCut,
    FrameCountOverflow,
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Usage => "compare_rebased FULL SHORT START PREDECESSOR CONTROL CANDIDATE WATCH",
            Self::CandidateOption => "expected --short-candidate ROW or --stock-only",
            Self::MissingRow => "missing row",
            Self::WatchOrRecorderDiffers => "original watch coverage or recorder differs",
            Self::NoPredecessorCut => "no predecessor cut",
            Self::FrameCountOverflow => "frame count overflow",
        })
    }
}

impl std::fmt::Debug for Fault {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Lock(message) | Self::Differs(message) => formatter.write_str(message),
            Self::Refused(refusal) => write!(formatter, "{refusal}"),
            Self::Cache(error) => write!(formatter, "{error:?}"),
            Self::Codec(error) => write!(formatter, "{error:?}"),
            Self::Number(error) => write!(formatter, "{error}"),
            Self::Count(error) => write!(formatter, "{error}"),
            Self::Read(error) | Self::Output(error) => write!(formatter, "{error}"),
            Self::Predecessor(error) => write!(formatter, "{error:?}"),
        }
    }
}

fn open(root: &Path, id: &str) -> Result<Cache, Fault> {
    let lock = Lock::read(&root.join("lsnes.toml")).map_err(Fault::Lock)?;
    let row = lock
        .row(&RowId(id.to_owned()))
        .ok_or(Fault::Refused(Refusal::MissingRow))?;
    Cache::open(&root.join("cache"), row).map_err(Fault::Cache)
}

fn encoded(record: &FrameRecord) -> Result<Vec<u8>, codec::CodecError> {
    let mut bytes = Vec::new();
    codec::encode(record, &mut bytes)?;
    Ok(bytes)
}

fn compare(expected: &FrameRecord, actual: FrameRecord, id: &str) -> Result<(), Fault> {
    let rebased = FrameRecord {
        index: expected.index,
        ..actual
    };
    let original_bytes = encoded(expected).map_err(Fault::Codec)?;
    let resumed_bytes = encoded(&rebased).map_err(Fault::Codec)?;
    if original_bytes == resumed_bytes {
        Ok(())
    } else {
        Err(Fault::Differs(format!(
            "{id} original cut {} differs: {}",
            expected.index,
            differing_fields(expected, &rebased)
        )))
    }
}

fn differing<T: PartialEq>(name: &str, expected: &T, actual: &T) -> Option<String> {
    if expected == actual {
        None
    } else {
        Some(name.to_owned())
    }
}

fn differing_fields(expected: &FrameRecord, rebased: &FrameRecord) -> String {
    [
        differing("video_frame", &expected.video_frame, &rebased.video_frame),
        differing("pad", &expected.pad, &rebased.pad),
        differing("cut", &expected.cut, &rebased.cut),
        differing(
            "joypad_reads",
            &expected.joypad_reads,
            &rebased.joypad_reads,
        ),
        differing("wait_entry", &expected.wait_entry, &rebased.wait_entry),
        differing("scan", &expected.scan, &rebased.scan),
        differing("cpu", &expected.cpu, &rebased.cpu),
        differing("wram", &expected.wram, &rebased.wram),
        differing("vram", &expected.vram, &rebased.vram),
        differing("cgram", &expected.cgram, &rebased.cgram),
        differing("oam", &expected.oam, &rebased.oam),
        differing("sram", &expected.sram, &rebased.sram),
        differing("ppu", &expected.ppu, &rebased.ppu),
        differing("apu_log", &expected.apu_log, &rebased.apu_log),
        differing("hits", &expected.hits, &rebased.hits),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<String>>()
    .join(", ")
}

enum CandidateRow {
    OriginalId,
    Override(String),
    StockOnly,
}

struct RebaseRequest {
    full_path: String,
    short_path: String,
    start_frame: String,
    predecessor: String,
    control: String,
    candidate: String,
    watch_list: String,
    short_candidate: CandidateRow,
}

impl RebaseRequest {
    fn parse(args: Vec<String>) -> Result<Self, Refusal> {
        let mut arguments = args.into_iter();
        let full_path = arguments.next().ok_or(Refusal::Usage)?;
        let short_path = arguments.next().ok_or(Refusal::Usage)?;
        let start_frame = arguments.next().ok_or(Refusal::Usage)?;
        let predecessor = arguments.next().ok_or(Refusal::Usage)?;
        let control = arguments.next().ok_or(Refusal::Usage)?;
        let candidate = arguments.next().ok_or(Refusal::Usage)?;
        let watch_list = arguments.next().ok_or(Refusal::Usage)?;
        let short_candidate = match arguments.next() {
            None => Ok(CandidateRow::OriginalId),
            Some(flag) if flag == "--short-candidate" && arguments.len() == 1 => arguments
                .next()
                .map(CandidateRow::Override)
                .ok_or(Refusal::CandidateOption),
            Some(flag) if flag == "--stock-only" && arguments.len() == 0 => {
                Ok(CandidateRow::StockOnly)
            }
            Some(_) => Err(Refusal::CandidateOption),
        }?;
        Ok(Self {
            full_path,
            short_path,
            start_frame,
            predecessor,
            control,
            candidate,
            watch_list,
            short_candidate,
        })
    }
}

impl RebaseRequest {
    fn resumed_rows(&self) -> Vec<ResumedRow> {
        let resumed_candidate = match &self.short_candidate {
            CandidateRow::OriginalId => Some(self.candidate.as_str()),
            CandidateRow::Override(row) => Some(row.as_str()),
            CandidateRow::StockOnly => None,
        };
        std::iter::once(ResumedRow {
            id: self.control.clone(),
            short_id: self.control.clone(),
        })
        .chain(resumed_candidate.map(|short_id| ResumedRow {
            id: self.candidate.clone(),
            short_id: short_id.to_owned(),
        }))
        .collect()
    }
}

fn main() -> Result<(), Fault> {
    let request =
        RebaseRequest::parse(std::env::args().skip(1).collect()).map_err(Fault::Refused)?;
    let full = Path::new(&request.full_path);
    let short = Path::new(&request.short_path);
    let start: u64 = request.start_frame.parse().map_err(Fault::Number)?;
    let watch = request
        .watch_list
        .split(',')
        .map(|pc| u32::from_str_radix(pc, 16))
        .collect::<Result<Vec<u32>, std::num::ParseIntError>>()
        .map_err(Fault::Number)?;
    compare_original(full, &request, &watch, start)?;
    for row in request.resumed_rows() {
        compare_resumed(full, short, row, start)?;
    }
    Ok(())
}

struct ResumedRow {
    id: String,
    short_id: String,
}

fn compare_original(
    full: &Path,
    request: &RebaseRequest,
    watch: &[u32],
    start: u64,
) -> Result<(), Fault> {
    let RebaseRequest {
        control,
        candidate,
        predecessor,
        ..
    } = request;
    let mut base = open(full, control)?;
    let mut branch = open(full, candidate)?;
    for cache in [&base, &branch] {
        if cache.watched() == watch && cache.recorder() == base.recorder() {
            Ok(())
        } else {
            Err(Fault::Refused(Refusal::WatchOrRecorderDiffers))
        }?;
    }
    for (a, b) in base
        .records()
        .zip(branch.records())
        .take(usize::try_from(start).map_err(Fault::Count)?)
    {
        compare(
            &a.map_err(Fault::Cache)?,
            b.map_err(Fault::Cache)?,
            "common prefix",
        )?;
    }
    compare_predecessor(&mut base, predecessor, start)
}

fn compare_predecessor(base: &mut Cache, predecessor: &str, start: u64) -> Result<(), Fault> {
    let before = Frame(
        start
            .checked_sub(1)
            .ok_or(Fault::Refused(Refusal::NoPredecessorCut))?,
    );
    let mut previous = base.record(before).map_err(Fault::Cache)?;
    previous.hits.clear();
    let mut raw = lsnes::blank();
    lsnes::decode(&std::fs::read(predecessor).map_err(Fault::Read)?, &mut raw)
        .map_err(Fault::Predecessor)?;
    compare(&previous, raw, "native predecessor")
}

fn compare_resumed(full: &Path, short: &Path, row: ResumedRow, start: u64) -> Result<(), Fault> {
    let ResumedRow { id, short_id } = row;
    let mut expected = open(full, &id)?;
    let mut actual = open(short, &short_id)?;
    if expected.watched() == actual.watched() && expected.recorder() == actual.recorder() {
        Ok(())
    } else {
        Err(Fault::Differs(format!(
            "{id} resumed watch coverage or recorder differs"
        )))
    }?;
    let count = actual.entries().len();
    if start
        .checked_add(u64::try_from(count).map_err(Fault::Count)?)
        .ok_or(Fault::Refused(Refusal::FrameCountOverflow))?
        > u64::try_from(expected.entries().len()).map_err(Fault::Count)?
    {
        Err(Fault::Differs(format!(
            "{id} resumes beyond the original recording"
        )))
    } else {
        Ok(())
    }?;
    for (a, b) in expected
        .records()
        .skip(usize::try_from(start).map_err(Fault::Count)?)
        .zip(actual.records())
    {
        compare(&a.map_err(Fault::Cache)?, b.map_err(Fault::Cache)?, &id)?;
    }
    writeln!(
        std::io::stdout().lock(),
        "{id}: {count} resumed records and watch traces match"
    )
    .map_err(Fault::Output)?;
    Ok(())
}
