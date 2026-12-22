mod lag_log;
mod movie_report;
mod requests;
pub use requests::watch_pc;
#[cfg(test)]
mod tests;

use crate::lsnes::{Capture, Lsnes};
use crate::record::room_seeds::{RoomSeed, RoomSeeds};
use crate::{FrameRecord, NmiKind, Start, Streams};
use std::path::{Path, PathBuf};
use std::time::Instant;

fn fail(message: impl core::fmt::Display) -> ! {
    eprintln!("oracle: {message}");
    std::process::exit(2)
}

fn or_exit<T>(result: Result<T, impl core::fmt::Display>) -> T {
    match result {
        Ok(value) => value,
        Err(error) => fail(error),
    }
}

fn read_file(path: &Path) -> Vec<u8> {
    or_exit(std::fs::read(path).map_err(|error| format!("{}: {error}", path.display())))
}

fn room_seeds(path: &Path, directory: &Path) -> Vec<RoomSeed> {
    or_exit(RoomSeeds::read_for(path, directory)).seed
}

fn word(wram: &[u8], address: usize) -> u16 {
    u16::from_le_bytes([wram[address], wram[address + 1]])
}

fn differing(left: &[u8], right: &[u8]) -> usize {
    left.iter()
        .zip(right)
        .enumerate()
        .filter(|&(address, (a, b))| a != b && !(0x1f00..0x2000).contains(&address))
        .count()
}

struct PendingSave {
    state: PathBuf,
    seeds: Vec<PathBuf>,
    rung: Option<(u64, Vec<u8>)>,
}

struct Cutting {
    ladder: crate::ladder::Ladder,
    every: u64,
}

impl Cutting {
    fn rung_after(&self, step: u64, frames: u64) -> bool {
        (step + 1).is_multiple_of(self.every) && step + 1 < frames
    }
}

struct SaveTargets<'a> {
    seeds: &'a [(Vec<RoomSeed>, PathBuf)],
    ladder: Option<&'a mut Cutting>,
}

fn save_after_step(
    lsnes: &mut Lsnes,
    targets: SaveTargets<'_>,
    (step, frames): (u64, u64),
    (requested, pending): (Option<PathBuf>, &mut Option<PendingSave>),
) {
    let SaveTargets {
        seeds: lists,
        ladder: mut cutting,
    } = targets;
    if let Some(save) = pending.take() {
        for target in save.seeds {
            or_exit(
                std::fs::copy(&save.state, &target)
                    .map_err(|error| format!("{}: {error}", save.state.display())),
            );
            println!("native seed {}: state after step {step}", target.display());
        }
        if let (Some((frame, record)), Some(cutting)) = (save.rung, cutting.as_deref_mut()) {
            or_exit(cutting.ladder.add(frame, &record, &save.state));
            println!("rung {}", cutting.ladder.state_path(frame).display());
        }
    }
    let mut seeds = Vec::new();
    for (list, directory) in lists {
        for seed in list.iter().filter(|seed| seed.movie_frame == step + 1) {
            or_exit(std::fs::write(
                directory.join(format!("{:04}.record", seed.room_index)),
                lsnes.raw(),
            ));
            seeds.push(directory.join(format!("{:04}.lss", seed.room_index)));
        }
    }
    let rung = cutting
        .filter(|cutting| cutting.rung_after(step, frames))
        .map(|_| (step + 1, lsnes.raw().to_vec()));
    if let Some(state) = requested {
        *pending = Some(PendingSave { state, seeds, rung });
    }
}

fn save_due(
    lists: &[(Vec<RoomSeed>, PathBuf)],
    cutting: Option<&Cutting>,
    (step, frames): (u64, u64),
) -> bool {
    lists
        .iter()
        .any(|(list, _)| list.iter().any(|seed| seed.movie_frame == step + 1))
        || matches!(cutting, Some(cutting) if cutting.rung_after(step, frames))
}

fn show_lag(mismatches: &mut usize, line: &str) {
    *mismatches += 1;
    if *mismatches <= 40 {
        println!("{line}");
    }
}

fn show_trace(frame: usize, record: &FrameRecord) {
    println!(
        "trace {frame}: state {:04x} door {:04x} wait {:?} cut {:?} hdmaen {:02x} dmap {:02x?}",
        word(&record.wram, 0x0998),
        word(&record.wram, 0x099c),
        record.wait_entry,
        record.cut,
        record.ppu.hdmaen,
        record
            .ppu
            .dma
            .iter()
            .map(|channel| channel[0])
            .collect::<Vec<u8>>()
    );
    for hit in &record.hits {
        println!(
            "  hit {:08x} {} {} {:02x?}",
            hit.pc, hit.beam.v, hit.beam.h, hit.peek
        );
    }
}

#[derive(Default)]
struct MovieTiming {
    lag: u64,
    overrun: u64,
    no_nmi: u64,
}

impl MovieTiming {
    fn observe(&mut self, record: &FrameRecord) {
        let Some(nmi) = record.nmi() else {
            self.no_nmi += 1;
            return;
        };
        if matches!(nmi.pad_poll, oracle_record::PadPoll::Skipped) {
            self.lag += 1;
        }
        if nmi.kind == NmiKind::Overrun {
            self.overrun += 1;
        }
    }
}

fn movie(arguments: &[String]) -> Result<(), requests::RequestError> {
    let requests::MovieRequest {
        rom,
        inputs,
        frames,
        seeds,
        streams,
        seed_report,
        lag_log,
        watch,
        trace,
        lag_comparison,
        native,
        capture,
        start,
        cutting,
        from_ladder,
    } = requests::MovieRequest::parse(arguments)?;
    let rom = read_file(&rom);
    let pads = or_exit(crate::inputs::read(&inputs));
    let frames = frames.unwrap_or(pads.len());
    let mut seeds = seeds.map(|(table, directory)| {
        movie_report::SeedObserver::new(room_seeds(&table, &directory), directory, seed_report)
    });
    let native: Vec<_> = native
        .into_iter()
        .map(|(table, directory)| (room_seeds(&table, &directory), directory))
        .collect();
    let mut lag_mismatches = 0;
    let (mut start, mut first) = match start {
        requests::MovieStart::PowerOn => (Start::PowerOn, 0),
        requests::MovieStart::InitialMovie(movie) => (Start::InitialMovie(read_file(&movie)), 0),
        requests::MovieStart::Saved { state, frame } => (Start::State(read_file(&state)), frame),
    };
    let mut cutting = cutting.map(|(every, directory)| {
        let ladder = or_exit(crate::ladder::Ladder::open(&directory, &inputs));
        Cutting { ladder, every }
    });
    if let Some(directory) = &from_ladder {
        let Some(target) = native
            .iter()
            .flat_map(|(list, _)| list.iter().map(|seed| seed.movie_frame.saturating_sub(1)))
            .min()
        else {
            fail(
                "--from-ladder resumes for --native-seeds; for another frame use `oracle ladder-rung`",
            )
        };
        let ladder = or_exit(crate::ladder::Ladder::open(directory, &inputs));
        match ladder.nearest(target) {
            Some(rung) => {
                let path = or_exit(ladder.resume_path(rung));
                start = Start::State(read_file(&path));
                first = or_exit(usize::try_from(rung).map_err(|_| "rung past the movie"));
                println!("from rung {} for step {target}", path.display());
            }
            None => println!("no rung at or before step {target}: from power-on"),
        }
    }
    let end = frames.min(pads.len());
    let lag_log = lag_log.map(|path| read_lag_log(&path, first..end));
    let mut oracle = or_exit(match &trace {
        Some((_, _, pcs)) => Lsnes::open_measuring(&rom, start, pcs, 0x099c),
        None => Lsnes::open(&rom, start),
    });
    let mut pending_save: Option<PendingSave> = None;
    if let Some(streams) = streams {
        or_exit(oracle.record_streams(streams));
    }
    let mut timing = MovieTiming::default();
    let started = Instant::now();
    let run = or_exit(u64::try_from(end).map_err(|_| "movie length exceeds u64"));
    for (frame, &pad) in pads.iter().enumerate().take(frames).skip(first) {
        let step = or_exit(u64::try_from(frame).map_err(|_| "movie frame exceeds u64"));
        let mut requested = None;
        let save = save_due(&native, cutting.as_ref(), (step, run));
        oracle.capture = if save { Capture::Full } else { capture };
        if save {
            requested = Some(or_exit(oracle.request_save()));
        }
        if let Some(&next) = pads.get(frame + 1) {
            oracle.preview(next);
        }
        let record: &FrameRecord = or_exit(oracle.step(pad));
        let record = record.clone();
        let record = &record;
        if !native.is_empty() || cutting.is_some() {
            save_after_step(
                &mut oracle,
                SaveTargets {
                    seeds: &native,
                    ladder: cutting.as_mut(),
                },
                (step, run),
                (requested, &mut pending_save),
            );
        }
        timing.observe(record);
        if let Some(log) = &lag_log
            && let Some(line) =
                movie_report::lag_difference(frame, record, &log[frame], lag_comparison)
        {
            show_lag(&mut lag_mismatches, &line);
        }
        if let Some((from, to, _)) = &trace
            && (*from..=*to).contains(&frame)
        {
            show_trace(frame, record);
        }
        if let Some((from, every)) = watch
            && frame >= from
            && frame.is_multiple_of(every)
        {
            let w = |address| word(&record.wram, address);
            println!(
                "watch {frame}: state {:04x} room {:04x} x {:04x} y {:04x} pose {:04x} hp {:04x} cut {:?} pad {:04x}",
                w(0x0998),
                w(0x079b),
                w(0x0af6),
                w(0x0afa),
                w(0x0a1c),
                w(0x09c2),
                record.cut,
                record.pad.0
            );
        }
        if let Some(seeds) = &mut seeds {
            seeds.observe(frame as u64 + 1, record);
        }
    }
    let MovieTiming {
        lag,
        overrun,
        no_nmi,
    } = timing;
    let seconds = started.elapsed().as_secs_f64();
    println!(
        "frames {frames} in {seconds:.2}s: {:.0} frames/s; NMIs without a joypad read {lag}, overrun NMIs {overrun}, frames without NMI {no_nmi}",
        frames.saturating_sub(first) as f64 / seconds
    );
    if let Some(seeds) = seeds {
        seeds.print_summary();
    }
    Ok(())
}

fn derive_seed(arguments: &[String]) {
    use crate::lsnes::NativeSeed;
    let [rom, base, out, rest @ ..] = arguments else {
        fail("derive-seed ROM BASE.lss OUT.lss [--word OFFSET=VALUE]...")
    };
    let rom = read_file(Path::new(rom));
    let base = or_exit(NativeSeed::read(Path::new(base)));
    let mut seed = base.clone();
    let mut options = rest.iter();
    while let Some(option) = options.next() {
        match option.as_str() {
            "--word" => seed.words.push(or_exit(
                or_exit(options.next().ok_or("--word OFFSET=VALUE")).parse(),
            )),
            other => fail(format!("unknown option {other}")),
        }
    }
    let out = Path::new(out);
    if let Some(parent) = out.parent() {
        or_exit(std::fs::create_dir_all(parent));
    }
    or_exit(seed.write(out));
    let step = |seed: &NativeSeed| {
        let mut lsnes = or_exit(Lsnes::open(&rom, Start::State(seed.state.clone())));
        or_exit(seed.apply(&mut lsnes));
        or_exit(lsnes.step(crate::record::Pad(0))).wram.clone()
    };
    let plain = step(&base);
    let derived = step(&or_exit(NativeSeed::read(out)));
    for word in &seed.words {
        let (kept, report) = seed_write_report(*word, &plain, &derived);
        println!("{report}");
        if kept == SeedWrite::Lost {
            fail(format!("${:05X} did not keep its write", word.offset));
        }
    }
    println!(
        "derived {}: every word kept at load; {} work-RAM bytes differ from the base after one step",
        out.display(),
        differing(&derived, &plain)
    );
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SeedWrite {
    Kept,
    Lost,
}

fn seed_write_report(
    word: crate::lsnes::WramWord,
    plain: &[u8],
    derived: &[u8],
) -> (SeedWrite, String) {
    let (before, after) = (word.read(plain), word.read(derived));
    let (kept, status) = if after == word.value || after != before {
        (SeedWrite::Kept, "kept at load")
    } else {
        (SeedWrite::Lost, "LOST")
    };
    (kept, format!("${:05X}: {status}", word.offset))
}

pub fn main(arguments: &[String]) -> i32 {
    match arguments.split_first() {
        Some((command, rest)) if command == "movie" => or_exit(movie(rest)),
        Some((command, rest)) if command == "corpus" => return or_exit(corpus(rest)),
        Some((command, rest)) if command == "trace" => trace(rest),
        Some((command, rest)) if command == "measure" => measure(rest),
        Some((command, rest)) if command == "derive-seed" => derive_seed(rest),
        Some((command, rest)) if command == "ladder-check" => return ladder_check(rest),
        Some((command, rest)) if command == "ladder-rung" => ladder_rung(rest),
        _ => fail("usage: oracle movie ROM INPUTS [...]"),
    }
    0
}

fn ladder_check(arguments: &[String]) -> i32 {
    let usage = "ladder-check ROM INPUTS DIR [--rungs A..B]";
    let [rom, inputs, directory, rest @ ..] = arguments else {
        fail(usage)
    };
    let rungs = match rest {
        [] => 0..=u64::MAX,
        [option, range] if option == "--rungs" => {
            let Some((Ok(low), Ok(high))) = range
                .split_once("..")
                .map(|(low, high)| (low.parse(), high.parse()))
            else {
                fail(usage)
            };
            low..=high
        }
        _ => fail(usage),
    };
    let rom = read_file(Path::new(rom));
    let pads = or_exit(crate::inputs::read(Path::new(inputs)));
    let ladder = or_exit(crate::ladder::Ladder::open(
        Path::new(directory),
        Path::new(inputs),
    ));
    let frames: Vec<u64> = ladder.frames().collect();
    let (mut equal, mut different) = (0u32, 0u32);
    for pair in frames.windows(2) {
        let &[from, to] = pair else { continue };
        if !rungs.contains(&from) {
            continue;
        }
        let started = Instant::now();
        let verdict = check_rung(&rom, &pads, &ladder, from..to);
        let seconds = started.elapsed().as_secs_f64();
        match verdict {
            Ok(parts) if parts.is_empty() => {
                equal += 1;
                println!("rung {from} -> {to}: equal ({seconds:.0}s)");
            }
            Ok(parts) => {
                different += 1;
                let parts: Vec<String> = parts
                    .iter()
                    .map(|(part, bytes)| format!("{part} {bytes}"))
                    .collect();
                println!(
                    "rung {from} -> {to}: different, bytes {} ({seconds:.0}s)",
                    parts.join(", ")
                );
            }
            Err(error) => {
                different += 1;
                println!("rung {from} -> {to}: failed: {error}");
            }
        }
    }
    println!(
        "ladder-check: {equal} equal, {different} different or failed, of {}",
        equal + different
    );
    i32::from(different > 0)
}

fn check_rung(
    rom: &[u8],
    pads: &[crate::Pad],
    ladder: &crate::ladder::Ladder,
    frames: std::ops::Range<u64>,
) -> Result<Vec<(&'static str, usize)>, String> {
    let std::ops::Range {
        start: from,
        end: to,
    } = frames;
    let path = ladder.resume_path(from)?;
    let (stored, streams) = ladder.read_record(to)?;
    let state = std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let steps = usize::try_from(from)
        .ok()
        .zip(usize::try_from(to).ok())
        .and_then(|(from, to)| pads.get(from..to))
        .ok_or_else(|| format!("rungs {from}..{to} lie past the movie's end"))?;
    let mut lsnes = Lsnes::open(rom, Start::State(state)).map_err(|error| error.to_string())?;
    if let Some(streams) = streams {
        lsnes
            .record_streams(streams)
            .map_err(|error| error.to_string())?;
    }
    let last = steps.len().saturating_sub(1);
    let after = usize::try_from(to).ok().and_then(|to| pads.get(to));
    for (step, &pad) in steps.iter().enumerate() {
        lsnes.capture = if step == last {
            Capture::Full
        } else {
            Capture::Registers
        };
        if let Some(&next) = steps.get(step + 1).or(after) {
            lsnes.preview(next);
        }
        lsnes.step(pad).map_err(|error| error.to_string())?;
    }
    Ok(crate::ladder::differences(lsnes.raw(), &stored))
}

fn ladder_rung(arguments: &[String]) {
    let [inputs, directory, frame] = arguments else {
        fail("ladder-rung INPUTS DIR FRAME")
    };
    let frame = or_exit(frame.parse().map_err(|_| "ladder-rung INPUTS DIR FRAME"));
    let ladder = or_exit(crate::ladder::Ladder::open(
        Path::new(directory),
        Path::new(inputs),
    ));
    match ladder.nearest(frame) {
        Some(rung) => {
            let path = or_exit(ladder.resume_path(rung));
            println!("{rung} {}", path.display());
        }
        None => fail(format!("no rung at or before frame {frame}")),
    }
}

fn read_lag_log(path: &Path, frames: std::ops::Range<usize>) -> Vec<lag_log::LagFrame> {
    or_exit(
        std::fs::read(path)
            .map_err(|error| error.to_string())
            .and_then(|bytes| lag_log::parse(&bytes))
            .and_then(|log| {
                lag_log::check_coverage(log.len(), frames)?;
                Ok(log)
            })
            .map_err(|error| format!("{}: {error}", path.display())),
    )
}

fn read_corpus_lock(path: &Path) -> crate::lock::Lock {
    let text = or_exit(
        std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display())),
    );
    let lock = or_exit(
        crate::lock::Lock::parse(&text).map_err(|error| format!("{}: {error}", path.display())),
    );
    let oracle = crate::lsnes::IDENTITY;
    let header = &lock.header;
    if header.oracle.emulator != oracle.emulator
        || header.oracle.version != oracle.version
        || header.oracle.fixes != oracle.fixes
        || header.oracle.server != crate::lsnes::server_sha256()
    {
        fail(format!("{}: incompatible oracle", path.display()));
    }
    let name = |value: &str| {
        !value.is_empty()
            && value
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    };
    for row in &lock.rows {
        if !name(&row.id.0)
            || matches!(&row.start, crate::lock::Start::Seed { capture, .. } if !name(capture))
        {
            fail(format!("{}: invalid row or seed name", path.display()));
        }
    }
    lock
}

struct CorpusWatch<'a> {
    id: &'a str,
    frame: u64,
    addresses: &'a [usize],
    last: Vec<Option<u16>>,
    cached: Option<crate::cache::Writer>,
}

impl CorpusWatch<'_> {
    fn record(&mut self, record: &FrameRecord) {
        let Self {
            id,
            frame,
            addresses,
            last,
            cached,
        } = self;
        if let Some(writer) = cached {
            or_exit(
                writer
                    .push(record)
                    .map_err(|error| format!("{id}: cache: {error}")),
            );
        }
        for hit in &record.hits {
            println!(
                "  {id} frame {frame}: pc ${:06x} at {},{}",
                hit.pc, hit.beam.v, hit.beam.h
            );
        }
        let changed_words = addresses.iter().zip(last).filter_map(|(&address, last)| {
            let value = word(&record.wram, address);
            match last.replace(value) {
                Some(previous) if previous == value => None,
                _ => Some((address, value)),
            }
        });
        for (address, value) in changed_words {
            println!("  {id} frame {frame}: ${address:04x}={value:#06x}");
        }
        *frame += 1;
    }
}

fn corpus(arguments: &[String]) -> Result<i32, requests::RequestError> {
    let requests::CorpusRequest {
        rom,
        lock,
        bundle,
        only,
        limit,
        shard,
        watched,
        watched_pcs,
        capture,
        cache,
    } = requests::CorpusRequest::parse(arguments)?;
    let rom = read_file(&rom);
    let lock = read_corpus_lock(&lock);
    for id in &only {
        if !lock.rows.iter().any(|row| row.id.0 == *id) {
            fail(format!("{id}: no such row in the lock"));
        }
    }
    let lsnes = cache.as_ref().map(|_| {
        or_exit(
            crate::lsnes::executable_sha256()
                .map_err(|error| format!("the lsnes executable: {error}")),
        )
    });
    let observing = crate::corpus::Observe {
        streams: cache.as_ref().map(|_| Streams::PpuAndApuLog),
        watch: &watched_pcs,
        capture,
        ..Default::default()
    };
    let (mut rows, mut failed) = (0u32, 0u32);
    let (mut ticks, mut frames, mut seconds) = (0u64, 0u64, 0.0f64);
    let entries = lock
        .rows
        .iter()
        .filter(|row| only.is_empty() || only.contains(&row.id.0))
        .enumerate()
        .filter(|(position, _)| shard.includes(*position))
        .map(|(_, row)| row)
        .take(limit);
    let mut pin_failure = None;
    for row in entries {
        let id = &row.id.0;
        let sources = match crate::corpus::Sources::read(&bundle, row) {
            Ok(sources) => sources,
            Err(error) => {
                pin_failure = match &error {
                    crate::corpus::RowError::Pin(pin) => Some(*pin),
                    _ => pin_failure,
                };
                failed += 1;
                println!("{id}: {error}");
                continue;
            }
        };
        let cached = cache.as_deref().map(|root| {
            or_exit(
                crate::cache::Writer::create(root, id)
                    .map(|writer| writer.watching(&watched_pcs))
                    .map_err(|error| format!("{}: {error}", root.display())),
            )
        });
        let mut watch = CorpusWatch {
            id,
            frame: 0,
            addresses: &watched,
            last: vec![None; watched.len()],
            cached,
        };
        let run = match crate::corpus::run_row_with(&rom, sources, &observing, &mut |record| {
            watch.record(record)
        }) {
            Ok(run) => run,
            Err(error) => {
                failed += 1;
                println!("{id}: {error}");
                continue;
            }
        };
        if let (Some(writer), Some(lsnes)) = (watch.cached, lsnes) {
            let bytes = or_exit(
                writer
                    .finish(row, lsnes)
                    .map_err(|error| format!("{id}: cache: {error}")),
            );
            println!("  {id} cache: {} frames, {bytes} bytes", run.frames);
        }
        rows += 1;
        ticks += u64::from(run.ticks);
        frames += run.frames;
        seconds += run.seconds;
        println!(
            "{id}: {} ticks, {} frames, {} overrun, {} without NMI, {} cut with the NMI running, {:.0} frames/s",
            run.ticks,
            run.frames,
            run.overrun,
            run.without_nmi,
            run.still_running,
            run.frames as f64 / run.seconds
        );
    }
    println!("rows run {rows}, failed or not run {failed}");
    if rows > 0 {
        println!(
            "{ticks} ticks, {frames} frames in {seconds:.1}s: {:.0} frames/s",
            frames as f64 / seconds
        );
    }
    if failed == 1
        && let Some(pin) = pin_failure
    {
        return Ok(pin as i32);
    }
    if failed != 0 {
        return Err(requests::RequestError::Invalid(format!(
            "{failed} rows failed"
        )));
    }
    Ok(0)
}

const FIRST_TRACE_FRAME: usize = 0;

fn trace_frame(value: &str) -> usize {
    match value.parse() {
        Ok(frame) => frame,
        Err(_invalid_frame) => FIRST_TRACE_FRAME,
    }
}

fn trace(arguments: &[String]) {
    let [rom, lock, bundle, id, from, to] = arguments else {
        fail("trace ROM LOCK BUNDLE ID FROM TO")
    };
    let rom = read_file(Path::new(rom));
    let lock = read_corpus_lock(Path::new(lock));
    let row = or_exit(
        lock.row(&crate::lock::RowId(id.clone()))
            .ok_or_else(|| format!("{id}: no such row in the lock")),
    );
    let sources = or_exit(crate::corpus::Sources::read(Path::new(bundle), row));
    let range = trace_frame(from)..=trace_frame(to);
    let mut frame = FIRST_TRACE_FRAME;
    let result = crate::corpus::run_row_with(
        &rom,
        sources,
        &crate::corpus::Observe {
            streams: Some(Streams::PpuAndApuLog),
            ..Default::default()
        },
        &mut |record| {
            if range.contains(&frame) {
                let w = |address| word(&record.wram, address);
                let apu: Vec<String> = record
                    .apu_log
                    .iter()
                    .take(12)
                    .map(|access| format!("{:?}{}={:02x}", access.kind, access.port, access.value))
                    .collect();
                println!(
                    "frame {frame}: cut {:?} cpu {:02x}:{:04x} state {:04x} room {:04x} apu[{}] {}",
                    record.cut,
                    record.cpu.k,
                    record.cpu.pc,
                    w(0x0998),
                    w(0x079b),
                    record.apu_log.len(),
                    apu.join(" ")
                );
            }
            frame += 1;
        },
    );
    if let Err(error) = result {
        fail(format!("{id}: {error}"));
    }
}

fn measure(arguments: &[String]) {
    let [rom_path, lock, bundle, ids @ ..] = arguments else {
        fail("measure ROM LOCK BUNDLE ID...")
    };
    let rom = read_file(Path::new(rom_path));
    let lock = read_corpus_lock(Path::new(lock));
    for id in ids {
        let row = or_exit(
            lock.row(&crate::lock::RowId(id.clone()))
                .ok_or_else(|| format!("{id}: no such row in the lock")),
        );
        let sources = or_exit(crate::corpus::Sources::read(Path::new(bundle), row));
        let mut measurements = crate::measure::Measurements::default();
        let result = crate::corpus::run_row_with(
            &rom,
            sources,
            &crate::corpus::Observe {
                streams: Some(Streams::PpuAndApuLog),
                watch: &crate::measure::WATCHED,
                peek: Some(crate::measure::PEEK),
                ..crate::corpus::Observe::default()
            },
            &mut |record| measurements.frame(record),
        );
        println!("### {id} (from its lsnes seed)");
        if let Err(error) = result {
            fail(format!("{id}: {error}"));
        }
        print!("{}", measurements.report(&rom));
    }
}
