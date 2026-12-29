use oracle_record::cache::Cache;
use oracle_record::lock::{Frame, Lock, RowId};
use oracle_record::{FrameRecord, codec, lsnes};
use std::error::Error;
use std::io::Write;
use std::path::Path;

fn open(root: &Path, id: &str) -> Result<Cache, Box<dyn Error>> {
    let lock = Lock::read(&root.join("lsnes.toml"))?;
    let row = lock.row(&RowId(id.to_owned())).ok_or("missing row")?;
    Ok(Cache::open(&root.join("cache"), row)?)
}

fn encoded(record: &FrameRecord) -> Result<Vec<u8>, codec::CodecError> {
    let mut bytes = Vec::new();
    codec::encode(record, &mut bytes)?;
    Ok(bytes)
}

fn compare(expected: &FrameRecord, actual: FrameRecord, id: &str) -> Result<(), Box<dyn Error>> {
    let rebased = FrameRecord {
        index: expected.index,
        ..actual
    };
    let original_bytes = encoded(expected)?;
    let resumed_bytes = encoded(&rebased)?;
    if original_bytes == resumed_bytes {
        Ok(())
    } else {
        Err(format!(
            "{id} original cut {} differs: {}",
            expected.index,
            differing_fields(expected, &rebased)
        )
        .into())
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
    fn parse(args: Vec<String>) -> Result<Self, &'static str> {
        const USAGE: &str = "compare_rebased FULL SHORT START PREDECESSOR CONTROL CANDIDATE WATCH";
        let mut arguments = args.into_iter();
        let full_path = arguments.next().ok_or(USAGE)?;
        let short_path = arguments.next().ok_or(USAGE)?;
        let start_frame = arguments.next().ok_or(USAGE)?;
        let predecessor = arguments.next().ok_or(USAGE)?;
        let control = arguments.next().ok_or(USAGE)?;
        let candidate = arguments.next().ok_or(USAGE)?;
        let watch_list = arguments.next().ok_or(USAGE)?;
        let option_error = "expected --short-candidate ROW or --stock-only";
        let short_candidate = match arguments.next() {
            None => Ok(CandidateRow::OriginalId),
            Some(flag) if flag == "--short-candidate" && arguments.len() == 1 => arguments
                .next()
                .map(CandidateRow::Override)
                .ok_or(option_error),
            Some(flag) if flag == "--stock-only" && arguments.len() == 0 => {
                Ok(CandidateRow::StockOnly)
            }
            Some(_) => Err(option_error),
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

fn main() -> Result<(), Box<dyn Error>> {
    let request = RebaseRequest::parse(std::env::args().skip(1).collect())?;
    let full = Path::new(&request.full_path);
    let short = Path::new(&request.short_path);
    let start: u64 = request.start_frame.parse()?;
    let watch = request
        .watch_list
        .split(',')
        .map(|pc| u32::from_str_radix(pc, 16))
        .collect::<Result<Vec<u32>, std::num::ParseIntError>>()?;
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
) -> Result<(), Box<dyn Error>> {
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
            Err("original watch coverage or recorder differs")
        }?;
    }
    for (a, b) in base
        .records()
        .zip(branch.records())
        .take(usize::try_from(start)?)
    {
        compare(&a?, b?, "common prefix")?;
    }
    let before = Frame(start.checked_sub(1).ok_or("no predecessor cut")?);
    let mut previous = base.record(before)?;
    previous.hits.clear();
    let mut raw = lsnes::blank();
    lsnes::decode(&std::fs::read(predecessor)?, &mut raw).map_err(|error| error.to_string())?;
    compare(&previous, raw, "native predecessor")
}

fn compare_resumed(
    full: &Path,
    short: &Path,
    row: ResumedRow,
    start: u64,
) -> Result<(), Box<dyn Error>> {
    let ResumedRow { id, short_id } = row;
    let mut expected = open(full, &id)?;
    let mut actual = open(short, &short_id)?;
    if expected.watched() == actual.watched() && expected.recorder() == actual.recorder() {
        Ok(())
    } else {
        Err(format!("{id} resumed watch coverage or recorder differs"))
    }?;
    let count = actual.entries().len();
    if start
        .checked_add(u64::try_from(count)?)
        .ok_or("frame count overflow")?
        > u64::try_from(expected.entries().len())?
    {
        Err(format!("{id} resumes beyond the original recording"))
    } else {
        Ok(())
    }?;
    for (a, b) in expected
        .records()
        .skip(usize::try_from(start)?)
        .zip(actual.records())
    {
        compare(&a?, b?, &id)?;
    }
    writeln!(
        std::io::stdout().lock(),
        "{id}: {count} resumed records and watch traces match"
    )?;
    Ok(())
}
