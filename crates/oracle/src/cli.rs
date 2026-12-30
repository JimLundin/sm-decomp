mod lag_log;
mod movie_report;
mod requests;
pub use requests::watch_pc;
#[cfg(test)]
mod tests;

use crate::lsnes::{Capture, Lsnes};
use crate::{FrameRecord, NmiKind, Start, Streams};
use oracle_record::room_seeds::{RoomSeed, RoomSeeds};
use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::measure::word;
use std::io::Write;

enum Output {
    Line,
    Report,
}

impl Output {
    fn write_fmt(self, message: std::fmt::Arguments<'_>) -> Result<(), String> {
        let mut out = std::io::stdout().lock();
        match self {
            Self::Line => writeln!(out, "{message}"),
            Self::Report => out.write_fmt(message),
        }
        .map_err(|error| error.to_string())
    }
}

fn read_file(path: &Path) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))
}

fn seed_observer(
    paths: &requests::SeedPaths,
    report_style: requests::SeedReport,
) -> Result<movie_report::SeedObserver, String> {
    room_seeds(&paths.table, &paths.directory)
        .map(|list| movie_report::SeedObserver::new(list, paths.directory.clone(), report_style))
}

fn room_seeds(path: &Path, directory: &Path) -> Result<Vec<RoomSeed>, String> {
    RoomSeeds::read_for(path, directory).map(|seeds| seeds.seed)
}

fn frames_per_second(frames: u64, seconds: f64) -> f64 {
    std::time::Duration::from_secs(frames).as_secs_f64() / seconds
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
    rung: Option<PendingRung>,
}

struct PendingRung {
    frame: u64,
    record: Vec<u8>,
}

struct Cutting {
    ladder: crate::ladder::Ladder,
    every: u64,
}

impl Cutting {
    fn open(cut: &requests::LadderCut, inputs: &Path) -> Result<Self, String> {
        crate::ladder::Ladder::open(&cut.directory, inputs).map(|ladder| Self {
            ladder,
            every: cut.every,
        })
    }

    const fn is_rung_due(&self, step: MovieStep) -> bool {
        step.number.strict_add(1).is_multiple_of(self.every)
            && step.number.strict_add(1) < step.frames
    }
}

struct NativeSeeds {
    seeds: Vec<RoomSeed>,
    directory: PathBuf,
}

impl NativeSeeds {
    fn read(paths: &requests::SeedPaths) -> Result<Self, String> {
        Ok(Self {
            seeds: room_seeds(&paths.table, &paths.directory)?,
            directory: paths.directory.clone(),
        })
    }

    fn seeds_after(&self, step: MovieStep) -> impl Iterator<Item = &RoomSeed> {
        self.seeds
            .iter()
            .filter(move |seed| seed.movie_frame == step.number.strict_add(1))
    }
}

#[derive(Clone, Copy)]
struct MovieStep {
    number: u64,
    frames: u64,
}

struct MovieSaves {
    native: Vec<NativeSeeds>,
    cutting: Option<Cutting>,
    pending: Option<PendingSave>,
}

impl MovieSaves {
    fn finish_pending(&mut self, step: u64) -> Result<(), String> {
        let Some(save) = self.pending.take() else {
            return Ok(());
        };
        for target in save.seeds {
            let _ = std::fs::copy(&save.state, &target)
                .map_err(|error| format!("{}: {error}", save.state.display()))?;
            write!(
                Output::Line,
                "native seed {}: state after step {step}",
                target.display()
            )?;
        }
        if let (Some(PendingRung { frame, record }), Some(plan)) = (save.rung, &mut self.cutting) {
            plan.ladder.add(frame, &record, &save.state)?;
            write!(
                Output::Line,
                "rung {}",
                plan.ladder.state_path(frame).display()
            )?;
        }
        Ok(())
    }

    fn after_step(
        &mut self,
        lsnes: &Lsnes,
        step: MovieStep,
        requested: Option<PathBuf>,
    ) -> Result<(), String> {
        self.finish_pending(step.number)?;
        let seeds = self
            .native
            .iter()
            .flat_map(|list| {
                list.seeds_after(step)
                    .map(|seed| write_seed_record(lsnes, seed, &list.directory))
            })
            .collect::<Result<Vec<PathBuf>, String>>()?;
        let rung = self
            .cutting
            .as_ref()
            .filter(|plan| plan.is_rung_due(step))
            .map(|_| PendingRung {
                frame: step.number.strict_add(1),
                record: lsnes.raw().to_vec(),
            });
        if let Some(state) = requested {
            self.pending = Some(PendingSave { state, seeds, rung });
        }
        Ok(())
    }

    fn is_due(&self, step: MovieStep) -> bool {
        self.native
            .iter()
            .any(|list| list.seeds_after(step).next().is_some())
            || matches!(&self.cutting, Some(plan) if plan.is_rung_due(step))
    }
}

fn show_watch(frame: usize, sample: &FrameRecord) -> Result<(), String> {
    let wram = &sample.wram;
    let state = word(wram, 0x0998)?;
    let room = word(wram, 0x079b)?;
    let x = word(wram, 0x0af6)?;
    let y = word(wram, 0x0afa)?;
    let pose = word(wram, 0x0a1c)?;
    let hp = word(wram, 0x09c2)?;
    write!(
        Output::Line,
        "watch {frame}: state {:04x} room {:04x} x {:04x} y {:04x} pose {:04x} hp {:04x} cut {:?} pad {:04x}",
        state,
        room,
        x,
        y,
        pose,
        hp,
        sample.cut,
        sample.pad.0
    )?;
    Ok(())
}

fn show_trace(frame: usize, record: &FrameRecord) -> Result<(), String> {
    write!(
        Output::Line,
        "trace {frame}: state {:04x} door {:04x} wait {:?} cut {:?} hdmaen {:02x} dmap {:02x?}",
        word(&record.wram, 0x0998)?,
        word(&record.wram, 0x099c)?,
        record.wait_entry,
        record.cut,
        record.ppu.hdmaen,
        record
            .ppu
            .dma
            .iter()
            .map(|channel| channel[0])
            .collect::<Vec<u8>>()
    )?;
    for hit in &record.hits {
        write!(
            Output::Line,
            "  hit {:08x} {} {} {:02x?}",
            hit.pc,
            hit.beam.v,
            hit.beam.h,
            hit.peek
        )?;
    }
    Ok(())
}

#[derive(Default)]
struct MovieTiming {
    expected_lag: Option<Vec<lag_log::LagFrame>>,
    lag_mismatches: usize,
    lag: u64,
    overrun: u64,
    no_nmi: u64,
}

impl MovieTiming {
    fn show_lag(&mut self, detail: &str) -> Result<(), String> {
        self.lag_mismatches = self.lag_mismatches.strict_add(1);
        if self.lag_mismatches <= 40 {
            write!(Output::Line, "{detail}")?;
        }
        Ok(())
    }

    fn summary(
        &self,
        elapsed: std::time::Duration,
        frames: std::ops::Range<usize>,
    ) -> Result<(), String> {
        let std::ops::Range {
            start: first,
            end: requested_frames,
        } = frames;
        let Self {
            lag,
            overrun,
            no_nmi,
            ..
        } = self;
        let seconds = elapsed.as_secs_f64();
        write!(
            Output::Line,
            "frames {requested_frames} in {seconds:.2}s: {:.0} frames/s; NMIs without a joypad read {lag}, overrun NMIs {overrun}, frames without NMI {no_nmi}",
            frames_per_second(
                u64::try_from(requested_frames.saturating_sub(first))
                    .map_err(|error| error.to_string())?,
                seconds
            )
        )
    }

    fn report(
        &mut self,
        frame: usize,
        sample: &FrameRecord,
        request: &requests::MovieRequest,
    ) -> Result<(), String> {
        self.observe(sample);
        self.report_lag(frame, sample, request)?;
        if matches!(request.trace.as_ref(), Some(trace) if trace.frames.contains(&frame)) {
            show_trace(frame, sample)?;
        }
        if matches!(
            request.watch.as_ref(),
            Some(watch) if frame >= watch.from && frame.is_multiple_of(watch.every)
        ) {
            show_watch(frame, sample)?;
        }
        Ok(())
    }

    fn report_lag(
        &mut self,
        frame: usize,
        sample: &FrameRecord,
        request: &requests::MovieRequest,
    ) -> Result<(), String> {
        let Some(log) = &self.expected_lag else {
            return Ok(());
        };
        let logged = log.get(frame).ok_or("missing lag frame")?;
        match movie_report::lag_difference(frame, sample, logged, request.lag_comparison)? {
            Some(detail) => self.show_lag(&detail),
            None => Ok(()),
        }
    }

    fn observe(&mut self, record: &FrameRecord) {
        match record.nmi() {
            None => self.no_nmi = self.no_nmi.strict_add(1),
            Some(nmi) => self.observe_nmi(nmi),
        }
    }

    fn observe_nmi(&mut self, nmi: oracle_record::Nmi) {
        if matches!(nmi.pad_poll, oracle_record::PadPoll::Skipped) {
            self.lag = self.lag.strict_add(1);
        }
        if nmi.kind == NmiKind::Overrun {
            self.overrun = self.overrun.strict_add(1);
        }
    }
}

fn write_seed_record(lsnes: &Lsnes, seed: &RoomSeed, directory: &Path) -> Result<PathBuf, String> {
    std::fs::write(
        directory.join(format!("{:04}.record", seed.room_index)),
        lsnes.raw(),
    )
    .map_err(|error| error.to_string())?;
    Ok(directory.join(format!("{:04}.lss", seed.room_index)))
}

struct MovieResume {
    start: Start,
    first: usize,
}

fn movie_start(
    start: &requests::MovieStart,
    from_ladder: Option<&Path>,
    inputs: &Path,
    native_seeds: &[NativeSeeds],
) -> Result<MovieResume, requests::RequestError> {
    let resume = match start {
        requests::MovieStart::PowerOn => MovieResume {
            start: Start::PowerOn,
            first: 0,
        },
        requests::MovieStart::InitialMovie(movie) => MovieResume {
            start: Start::InitialMovie(read_file(movie)?),
            first: 0,
        },
        requests::MovieStart::Saved { state, frame } => MovieResume {
            start: Start::State(read_file(state)?),
            first: *frame,
        },
    };
    match from_ladder {
        Some(directory) => ladder_resume(directory, inputs, native_seeds, resume),
        None => Ok(resume),
    }
}

fn ladder_resume(
    directory: &Path,
    inputs: &Path,
    native_seeds: &[NativeSeeds],
    resume: MovieResume,
) -> Result<MovieResume, requests::RequestError> {
    let Some(target) = native_seeds
        .iter()
        .flat_map(|list| &list.seeds)
        .map(|seed| seed.movie_frame.saturating_sub(1))
        .min()
    else {
        return Err(requests::RequestError::Compatibility);
    };
    let ladder = crate::ladder::Ladder::open(directory, inputs)?;
    match ladder.nearest(target) {
        Some(rung) => {
            let path = ladder.resume_path(rung)?;
            let start = Start::State(read_file(&path)?);
            let first = usize::try_from(rung).map_err(|_| "rung past the movie")?;
            write!(
                Output::Line,
                "from rung {} for step {target}",
                path.display()
            )?;
            Ok(MovieResume { start, first })
        }
        None => {
            write!(
                Output::Line,
                "no rung at or before step {target}: from power-on"
            )?;
            Ok(resume)
        }
    }
}

fn open_movie(
    request: &requests::MovieRequest,
    image: &[u8],
    initial: Start,
) -> Result<Lsnes, String> {
    let mut oracle = match &request.trace {
        Some(trace) => Lsnes::open_measuring(image, initial, &trace.pcs, 0x099c),
        None => Lsnes::open(image, initial),
    }
    .map_err(|error| error.to_string())?;
    if let Some(selection) = request.streams {
        oracle
            .record_streams(selection)
            .map_err(|error| error.to_string())?;
    }
    Ok(oracle)
}

fn movie(arguments: &[String]) -> Result<(), requests::RequestError> {
    let request = requests::MovieRequest::parse(arguments)?;
    let image = read_file(&request.rom)?;
    let pads = crate::inputs::read(&request.inputs)?;
    MoviePlay::open(&request, &image, pads.len())?.run(&request, &pads)
}

fn movie_observer(
    request: &requests::MovieRequest,
) -> Result<Option<movie_report::SeedObserver>, String> {
    request
        .seeds
        .as_ref()
        .map(|paths| seed_observer(paths, request.seed_report))
        .transpose()
}

fn movie_timing(
    request: &requests::MovieRequest,
    frames: std::ops::Range<usize>,
) -> Result<MovieTiming, String> {
    let expected_lag = request
        .lag_log
        .as_ref()
        .map(|path| read_lag_log(path, frames))
        .transpose()?;
    Ok(MovieTiming {
        expected_lag,
        ..MovieTiming::default()
    })
}

#[derive(Clone, Copy)]
struct MovieInput {
    pad: crate::Pad,
    next: Option<crate::Pad>,
}

struct MoviePlay {
    observer: Option<movie_report::SeedObserver>,
    saves: MovieSaves,
    oracle: Lsnes,
    timing: MovieTiming,
    first: usize,
    requested_frames: usize,
}

impl MoviePlay {
    fn open(
        request: &requests::MovieRequest,
        image: &[u8],
        pads: usize,
    ) -> Result<Self, requests::RequestError> {
        let requested_frames = request.frames.unwrap_or(pads);
        let observer = movie_observer(request)?;
        let native_seeds = request
            .native
            .iter()
            .map(NativeSeeds::read)
            .collect::<Result<Vec<NativeSeeds>, String>>()?;
        let MovieResume {
            start: initial,
            first,
        } = movie_start(
            &request.start,
            request.from_ladder.as_deref(),
            &request.inputs,
            &native_seeds,
        )?;
        let saves = MovieSaves {
            native: native_seeds,
            cutting: request
                .cutting
                .as_ref()
                .map(|cut| Cutting::open(cut, &request.inputs))
                .transpose()?,
            pending: None,
        };
        let timing = movie_timing(request, first..requested_frames.min(pads))?;
        Ok(Self {
            observer,
            saves,
            oracle: open_movie(request, image, initial)?,
            timing,
            first,
            requested_frames,
        })
    }

    fn run(
        mut self,
        request: &requests::MovieRequest,
        pads: &[crate::Pad],
    ) -> Result<(), requests::RequestError> {
        let started = Instant::now();
        let run = u64::try_from(self.requested_frames.min(pads.len()))
            .map_err(|_| "movie length exceeds u64")?;
        for (frame, &pad) in pads
            .iter()
            .enumerate()
            .take(self.requested_frames)
            .skip(self.first)
        {
            let step = MovieStep {
                number: u64::try_from(frame).map_err(|_| "movie frame exceeds u64")?,
                frames: run,
            };
            let input = MovieInput {
                pad,
                next: pads.get(frame.strict_add(1)).copied(),
            };
            let sample = self.frame(step, input, request.capture)?;
            self.timing.report(frame, &sample, request)?;
            self.observe(step, &sample)?;
        }
        self.timing
            .summary(started.elapsed(), self.first..self.requested_frames)?;
        if let Some(summary) = self.observer {
            summary.print_summary()?;
        }
        Ok(())
    }

    fn observe(&mut self, step: MovieStep, sample: &FrameRecord) -> Result<(), String> {
        match &mut self.observer {
            Some(watcher) => watcher.observe(step.number.strict_add(1), sample),
            None => Ok(()),
        }
    }

    fn frame(
        &mut self,
        step: MovieStep,
        input: MovieInput,
        capture: Capture,
    ) -> Result<FrameRecord, String> {
        let save = self.saves.is_due(step);
        self.oracle
            .capture_as(if save { Capture::Full } else { capture });
        let requested = if save {
            Some(
                self.oracle
                    .request_save()
                    .map_err(|error| error.to_string())?,
            )
        } else {
            None
        };
        if let Some(next) = input.next {
            self.oracle.preview(next);
        }
        let record: &FrameRecord = self
            .oracle
            .step(input.pad)
            .map_err(|error| error.to_string())?;
        let captured = record.clone();
        if !self.saves.native.is_empty() || self.saves.cutting.is_some() {
            self.saves.after_step(&self.oracle, step, requested)?;
        }
        Ok(captured)
    }
}

fn read_word_options(
    rest: &[String],
    words: &mut Vec<crate::lsnes::WramWord>,
) -> Result<(), String> {
    let mut options = rest.iter();
    while let Some(option) = options.next() {
        match option.as_str() {
            "--word" => {
                words.push(
                    options
                        .next()
                        .ok_or("--word OFFSET=VALUE")?
                        .parse::<crate::lsnes::WramWord>()?,
                );
                Ok(())
            }
            other => Err(format!("unknown option {other}")),
        }?;
    }
    Ok(())
}

fn report_kept_words(
    words: &[crate::lsnes::WramWord],
    plain: &[u8],
    derived: &[u8],
) -> Result<(), String> {
    for &word in words {
        let kept = SeedWrite::compare(word, plain, derived);
        write!(Output::Line, "{}", kept.report(word))?;
        if kept == SeedWrite::Lost {
            Err(format!("${:05X} did not keep its write", word.offset))
        } else {
            Ok(())
        }?;
    }
    Ok(())
}

fn derive_seed(arguments: &[String]) -> Result<(), String> {
    use crate::lsnes::NativeSeed;
    let [rom, base, out, rest @ ..] = arguments else {
        return Err("derive-seed ROM BASE.lss OUT.lss [--word OFFSET=VALUE]...".into());
    };
    let image = read_file(Path::new(rom))?;
    let original = NativeSeed::read(Path::new(base))?;
    let mut seed = original.clone();
    read_word_options(rest, &mut seed.words)?;
    let destination = Path::new(out);
    if let Some(parent) = destination.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    seed.write(destination)?;
    let step = |input: &NativeSeed| -> Result<_, String> {
        let mut lsnes = Lsnes::open(&image, Start::State(input.state.clone()))
            .map_err(|error| error.to_string())?;
        input.apply(&mut lsnes).map_err(|error| error.to_string())?;
        Ok(lsnes
            .step(oracle_record::Pad(0))
            .map_err(|error| error.to_string())?
            .wram
            .clone())
    };
    let plain = step(&original)?;
    let derived = step(&NativeSeed::read(destination)?)?;
    report_kept_words(&seed.words, &plain, &derived)?;
    write!(
        Output::Line,
        "derived {}: every word kept at load; {} work-RAM bytes differ from the base after one step",
        destination.display(),
        differing(&derived, &plain)
    )?;
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SeedWrite {
    Kept,
    Lost,
}

impl std::fmt::Display for SeedWrite {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Kept => "kept at load",
            Self::Lost => "LOST",
        })
    }
}

impl SeedWrite {
    fn compare(word: crate::lsnes::WramWord, plain: &[u8], derived: &[u8]) -> Self {
        let before = word.read(plain);
        let after = word.read(derived);
        if after == word.value || after != before {
            Self::Kept
        } else {
            Self::Lost
        }
    }

    fn report(self, word: crate::lsnes::WramWord) -> String {
        format!("${:05X}: {self}", word.offset)
    }
}

pub fn main(arguments: &[String]) -> i32 {
    match execute(arguments) {
        Ok(status) => status,
        Err(error) => {
            let _ = writeln!(std::io::stderr().lock(), "oracle: {error}");
            2
        }
    }
}

fn execute(arguments: &[String]) -> Result<i32, requests::RequestError> {
    const USAGE: &str = "usage: oracle movie ROM INPUTS [...]";
    let [command, operands @ ..] = arguments else {
        return Err(USAGE.into());
    };
    match command.as_str() {
        "movie" => movie(operands).map(|()| 0),
        "corpus" => corpus(operands),
        "trace" => Ok(trace(operands).map(|()| 0)?),
        "measure" => Ok(measure(operands).map(|()| 0)?),
        "derive-seed" => Ok(derive_seed(operands).map(|()| 0)?),
        "ladder-check" => Ok(ladder_check(operands)?),
        "ladder-rung" => Ok(ladder_rung(operands).map(|()| 0)?),
        _ => Err(USAGE.into()),
    }
}

fn ladder_rungs(options: &[String]) -> Option<std::ops::RangeInclusive<u64>> {
    match options {
        [] => Some(0..=u64::MAX),
        [option, range] if option == "--rungs" => {
            let (low, high) = range.split_once("..")?;
            Some(low.parse().ok()?..=high.parse().ok()?)
        }
        _ => None,
    }
}

#[derive(Default)]
struct LadderCounts {
    equal: u32,
    different: u32,
}

impl LadderCounts {
    const fn count_equal(&mut self) {
        self.equal = self.equal.strict_add(1);
    }

    const fn count_difference(&mut self) {
        self.different = self.different.strict_add(1);
    }

    fn tally(
        &mut self,
        [from, to]: [u64; 2],
        verdict: Result<Vec<crate::ladder::PartDifference>, String>,
        seconds: f64,
    ) -> Result<(), String> {
        match verdict {
            Ok(parts) if parts.is_empty() => {
                self.count_equal();
                write!(Output::Line, "rung {from} -> {to}: equal ({seconds:.0}s)")
            }
            Ok(parts) => {
                self.count_difference();
                let descriptions: Vec<String> = parts
                    .iter()
                    .map(|difference| format!("{} {}", difference.part, difference.bytes))
                    .collect();
                write!(
                    Output::Line,
                    "rung {from} -> {to}: different, bytes {} ({seconds:.0}s)",
                    descriptions.join(", ")
                )
            }
            Err(error) => {
                self.count_difference();
                write!(Output::Line, "rung {from} -> {to}: failed: {error}")
            }
        }
    }
}

fn ladder_check(arguments: &[String]) -> Result<i32, String> {
    let usage = "ladder-check ROM INPUTS DIR [--rungs A..B]";
    let [rom, inputs, directory, rest @ ..] = arguments else {
        return Err(usage.into());
    };
    let rungs = ladder_rungs(rest).ok_or(usage)?;
    let image = read_file(Path::new(rom))?;
    let pads = crate::inputs::read(Path::new(inputs))?;
    let ladder = crate::ladder::Ladder::open(Path::new(directory), Path::new(inputs))?;
    let frames: Vec<u64> = ladder.frames().collect();
    let mut counts = LadderCounts::default();
    for &[from, to] in frames
        .array_windows()
        .filter(|[from, _]| rungs.contains(from))
    {
        let started = Instant::now();
        let verdict = check_rung(&image, &pads, &ladder, from..to);
        let seconds = started.elapsed().as_secs_f64();
        counts.tally([from, to], verdict, seconds)?;
    }
    let LadderCounts { equal, different } = counts;
    write!(
        Output::Line,
        "ladder-check: {equal} equal, {different} different or failed, of {}",
        equal.strict_add(different)
    )?;
    Ok(i32::from(different > 0))
}

fn check_rung(
    rom: &[u8],
    pads: &[crate::Pad],
    ladder: &crate::ladder::Ladder,
    frames: std::ops::Range<u64>,
) -> Result<Vec<crate::ladder::PartDifference>, String> {
    let std::ops::Range {
        start: from,
        end: to,
    } = frames;
    let path = ladder.resume_path(from)?;
    let crate::ladder::StoredRung {
        bytes: stored,
        streams,
    } = ladder.read_record(to)?;
    let state = std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let steps = usize::try_from(from)
        .ok()
        .zip(usize::try_from(to).ok())
        .and_then(|(begin, end)| pads.get(begin..end))
        .ok_or_else(|| format!("rungs {from}..{to} lie past the movie's end"))?;
    let mut lsnes = Lsnes::open(rom, Start::State(state)).map_err(|error| error.to_string())?;
    if let Some(selection) = streams {
        lsnes
            .record_streams(selection)
            .map_err(|error| error.to_string())?;
    }
    let after = usize::try_from(to)
        .ok()
        .and_then(|end_index| pads.get(end_index));
    replay_steps(&mut lsnes, steps, after)?;
    Ok(crate::ladder::differences(lsnes.raw(), &stored))
}

fn replay_steps(
    lsnes: &mut Lsnes,
    steps: &[crate::Pad],
    after: Option<&crate::Pad>,
) -> Result<(), String> {
    let last = steps.len().saturating_sub(1);
    for (step, &pad) in steps.iter().enumerate() {
        lsnes.capture_as(if step == last {
            Capture::Full
        } else {
            Capture::Registers
        });
        if let Some(&next) = steps.get(step.strict_add(1)).or(after) {
            lsnes.preview(next);
        }
        let _ = lsnes.step(pad).map_err(|error| error.to_string())?;
    }
    Ok(())
}

fn ladder_rung(arguments: &[String]) -> Result<(), String> {
    let [inputs, directory, frame] = arguments else {
        return Err("ladder-rung INPUTS DIR FRAME".into());
    };
    let requested = frame.parse().map_err(|_| "ladder-rung INPUTS DIR FRAME")?;
    let ladder = crate::ladder::Ladder::open(Path::new(directory), Path::new(inputs))?;
    match ladder.nearest(requested) {
        Some(rung) => {
            let path = ladder.resume_path(rung)?;
            write!(Output::Line, "{rung} {}", path.display())?;
            Ok(())
        }
        None => Err(format!("no rung at or before frame {requested}")),
    }
}

fn read_lag_log(
    path: &Path,
    frames: std::ops::Range<usize>,
) -> Result<Vec<lag_log::LagFrame>, String> {
    std::fs::read(path)
        .map_err(|error| error.to_string())
        .and_then(|bytes| lag_log::parse(&bytes))
        .and_then(|log| lag_log::check_coverage(log.len(), frames).map(|()| log))
        .map_err(|error| format!("{}: {error}", path.display()))
}

fn is_lock_name(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

fn read_corpus_lock(path: &Path) -> Result<crate::lock::Lock, String> {
    let text =
        std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let lock =
        crate::lock::Lock::parse(&text).map_err(|error| format!("{}: {error}", path.display()))?;
    if lock.header.oracle == crate::lsnes::oracle() {
        Ok(())
    } else {
        Err(format!("{}: incompatible oracle", path.display()))
    }?;
    for row in &lock.rows {
        if !is_lock_name(row.id.as_str())
            || matches!(&row.start, crate::lock::Start::Seed { capture, .. } if !is_lock_name(capture))
        {
            Err(format!("{}: invalid row or seed name", path.display()))
        } else {
            Ok(())
        }?;
    }
    Ok(lock)
}

struct WatchedWord {
    address: usize,
    previous: Option<u16>,
}

impl WatchedWord {
    fn observe(&mut self, id: &str, frame: u64, wram: &[u8]) -> Result<(), String> {
        let address = self.address;
        let value = word(wram, address)?;
        if self.previous.replace(value) != Some(value) {
            write!(
                Output::Line,
                "  {id} frame {frame}: ${address:04x}={value:#06x}"
            )?;
        }
        Ok(())
    }
}

struct CorpusRecording {
    root: PathBuf,
    emulator: crate::lock::Sha256,
}

impl CorpusRecording {
    fn prepare(root: PathBuf) -> Result<Self, String> {
        let emulator = crate::lsnes::executable_sha256()
            .map_err(|error| format!("the lsnes executable: {error}"))?;
        Ok(Self { root, emulator })
    }

    fn start(&self, id: &str, addresses: &[u32]) -> Result<RowRecording, String> {
        let writer = crate::cache::Writer::create(&self.root, id)
            .map_err(|error| format!("{}: {error}", self.root.display()))?
            .watching(addresses);
        Ok(RowRecording {
            writer,
            emulator: self.emulator,
        })
    }
}

struct RowRecording {
    writer: crate::cache::Writer,
    emulator: crate::lock::Sha256,
}

struct CorpusWatch {
    frame: u64,
    words: Vec<WatchedWord>,
    cached: Option<RowRecording>,
}

impl CorpusWatch {
    fn record(&mut self, id: &str, record: &FrameRecord) -> Result<(), String> {
        let frame = self.frame;
        if let Some(RowRecording { writer, .. }) = &mut self.cached {
            writer
                .push(record)
                .map_err(|error| format!("{id}: cache: {error}"))?;
        }
        for hit in &record.hits {
            write!(
                Output::Line,
                "  {id} frame {frame}: pc ${:06x} at {},{}",
                hit.pc,
                hit.beam.v,
                hit.beam.h
            )?;
        }
        for watched in &mut self.words {
            watched.observe(id, frame, &record.wram)?;
        }
        self.frame = frame.strict_add(1);
        Ok(())
    }
}

#[derive(Default)]
struct CorpusTotals {
    rows: u32,
    failed: u32,
    ticks: u64,
    frames: u64,
    seconds: f64,
    pin_failure: Option<crate::corpus::InputPin>,
}

impl CorpusTotals {
    fn failure(&mut self, id: &str, error: &crate::corpus::RowError) -> Result<(), String> {
        if let &crate::corpus::RowError::Pin(pin) = error {
            self.pin_failure = Some(pin);
        }
        self.failed = self.failed.strict_add(1);
        write!(Output::Line, "{id}: {error}")
    }

    fn success(&mut self, id: &str, run: &crate::corpus::RowRun) -> Result<(), String> {
        self.rows = self.rows.strict_add(1);
        self.ticks = self.ticks.strict_add(u64::from(run.ticks));
        self.frames = self.frames.strict_add(run.frames);
        self.seconds += run.seconds;
        write!(
            Output::Line,
            "{id}: {} ticks, {} frames, {} overrun, {} without NMI, {} cut with the NMI running, {:.0} frames/s",
            run.ticks,
            run.frames,
            run.overrun,
            run.without_nmi,
            run.still_running,
            frames_per_second(run.frames, run.seconds)
        )?;
        Ok(())
    }

    fn finish(self) -> Result<i32, requests::RequestError> {
        let Self {
            rows,
            failed,
            ticks,
            frames,
            seconds,
            pin_failure,
        } = self;
        write!(Output::Line, "rows run {rows}, failed or not run {failed}")?;
        if rows > 0 {
            write!(
                Output::Line,
                "{ticks} ticks, {frames} frames in {seconds:.1}s: {:.0} frames/s",
                frames_per_second(frames, seconds)
            )?;
        }
        match (failed, pin_failure) {
            (0, _) => Ok(0),
            (1, Some(pin)) => Ok(pin.status()),
            _ => Err(requests::RequestError::Invalid(format!(
                "{failed} rows failed"
            ))),
        }
    }
}

struct CorpusRows {
    image: Vec<u8>,
    bundle: PathBuf,
    recording: Option<CorpusRecording>,
    watched: Vec<usize>,
    watched_pcs: Vec<u32>,
    capture: Capture,
}

enum RowOutcome {
    Ran(crate::corpus::RowRun),
    Failed(crate::corpus::RowError),
}

impl CorpusRows {
    fn observing(&self) -> crate::corpus::Observe<'_> {
        crate::corpus::Observe {
            streams: self.recording.as_ref().map(|_| Streams::PpuWithApu),
            watch: &self.watched_pcs,
            peek: None,
            capture: self.capture,
        }
    }

    fn row(&self, row: &crate::lock::Row, totals: &mut CorpusTotals) -> Result<(), String> {
        let id = row.id.as_str();
        match self.attempt(row)? {
            RowOutcome::Ran(run) => totals.success(id, &run),
            RowOutcome::Failed(error) => totals.failure(id, &error),
        }
    }

    fn attempt(&self, row: &crate::lock::Row) -> Result<RowOutcome, String> {
        match crate::corpus::Sources::read(&self.bundle, row) {
            Ok(sources) => self.run(row, &sources),
            Err(error) => Ok(RowOutcome::Failed(error)),
        }
    }

    fn run(
        &self,
        row: &crate::lock::Row,
        sources: &crate::corpus::Sources,
    ) -> Result<RowOutcome, String> {
        let id = row.id.as_str();
        let cached = self
            .recording
            .as_ref()
            .map(|plan| plan.start(id, &self.watched_pcs))
            .transpose()?;
        let mut watch = CorpusWatch {
            frame: 0,
            words: self
                .watched
                .iter()
                .map(|&address| WatchedWord {
                    address,
                    previous: None,
                })
                .collect(),
            cached,
        };
        let ran =
            crate::corpus::run_row_with(&self.image, sources, &self.observing(), &mut |record| {
                watch.record(id, record)
            });
        match ran {
            Ok(run) => {
                cache_report(row, &run, watch.cached)?;
                Ok(RowOutcome::Ran(run))
            }
            Err(crate::corpus::RowError::Observation(error)) => Err(error),
            Err(error) => Ok(RowOutcome::Failed(error)),
        }
    }
}

fn cache_report(
    row: &crate::lock::Row,
    run: &crate::corpus::RowRun,
    cached: Option<RowRecording>,
) -> Result<(), String> {
    match cached {
        Some(RowRecording { writer, emulator }) => {
            let id = row.id.as_str();
            let bytes = writer
                .finish(row, emulator)
                .map_err(|error| format!("{id}: cache: {error}"))?;
            write!(
                Output::Line,
                "  {id} cache: {} frames, {bytes} bytes",
                run.frames
            )
        }
        None => Ok(()),
    }
}

fn require_rows(manifest: &crate::lock::Lock, only: &[String]) -> Result<(), String> {
    for id in only {
        if manifest
            .rows
            .iter()
            .any(|row| row.id.as_str() == id.as_str())
        {
            Ok(())
        } else {
            Err(format!("{id}: no such row in the lock"))
        }?;
    }
    Ok(())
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
    let image = read_file(&rom)?;
    let manifest = read_corpus_lock(&lock)?;
    require_rows(&manifest, &only)?;
    let rows = CorpusRows {
        image,
        bundle,
        recording: cache.map(CorpusRecording::prepare).transpose()?,
        watched,
        watched_pcs,
        capture,
    };
    let mut totals = CorpusTotals::default();
    let entries = manifest
        .rows
        .iter()
        .filter(|row| only.is_empty() || only.iter().any(|id| id.as_str() == row.id.as_str()))
        .enumerate()
        .filter(|&(position, _)| shard.has_sample(position))
        .map(|(_, row)| row)
        .take(limit);
    for row in entries {
        rows.row(row, &mut totals)?;
    }
    totals.finish()
}

const FIRST_TRACE_FRAME: usize = 0;

fn trace_frame(value: &str) -> usize {
    match value.parse() {
        Ok(frame) => frame,
        Err(_invalid_frame) => FIRST_TRACE_FRAME,
    }
}

fn show_traced_frame(frame: usize, record: &FrameRecord) -> Result<(), String> {
    let wram = &record.wram;
    let apu: Vec<String> = record
        .apu_log
        .iter()
        .take(12)
        .map(|access| format!("{:?}{}={:02x}", access.kind, access.port, access.value))
        .collect();
    let cut = record.cut;
    let bank = record.cpu.k;
    let pc = record.cpu.pc;
    let state = word(wram, 0x0998)?;
    let room_id = word(wram, 0x079b)?;
    write!(
        Output::Line,
        "frame {frame}: cut {:?} cpu {:02x}:{:04x} state {:04x} room {:04x} apu[{}] {}",
        cut,
        bank,
        pc,
        state,
        room_id,
        record.apu_log.len(),
        apu.join(" ")
    )?;
    Ok(())
}

fn trace(arguments: &[String]) -> Result<(), String> {
    let [rom, lock, bundle, id, from, to] = arguments else {
        return Err("trace ROM LOCK BUNDLE ID FROM TO".into());
    };
    let image = read_file(Path::new(rom))?;
    let manifest = read_corpus_lock(Path::new(lock))?;
    let row = manifest
        .row(&crate::lock::RowId(id.clone()))
        .ok_or_else(|| format!("{id}: no such row in the lock"))?;
    let sources =
        crate::corpus::Sources::read(Path::new(bundle), row).map_err(|error| error.to_string())?;
    let range = trace_frame(from)..=trace_frame(to);
    let mut frame = FIRST_TRACE_FRAME;
    let result = crate::corpus::run_row_with(
        &image,
        &sources,
        &crate::corpus::Observe {
            streams: Some(Streams::PpuWithApu),
            watch: &[],
            peek: None,
            capture: Capture::Full,
        },
        &mut |record| {
            if range.contains(&frame) {
                show_traced_frame(frame, record)?;
            }
            frame = frame.strict_add(1);
            Ok(())
        },
    );
    match result {
        Err(error) => Err(format!("{id}: {error}")),
        Ok(_) => Ok(()),
    }
}

fn measure(arguments: &[String]) -> Result<(), String> {
    let [rom_path, lock, bundle, ids @ ..] = arguments else {
        return Err("measure ROM LOCK BUNDLE ID...".into());
    };
    let rom = read_file(Path::new(rom_path))?;
    let manifest = read_corpus_lock(Path::new(lock))?;
    for id in ids {
        let row = manifest
            .row(&crate::lock::RowId(id.clone()))
            .ok_or_else(|| format!("{id}: no such row in the lock"))?;
        let sources = crate::corpus::Sources::read(Path::new(bundle), row)
            .map_err(|error| error.to_string())?;
        let mut measurements = crate::measure::Measurements::default();
        let result = crate::corpus::run_row_with(
            &rom,
            &sources,
            &crate::corpus::Observe {
                streams: Some(Streams::PpuWithApu),
                watch: &crate::measure::WATCHED,
                peek: Some(crate::measure::PEEK),
                capture: Capture::Full,
            },
            &mut |record| measurements.frame(record),
        );
        write!(Output::Line, "### {id} (from its lsnes seed)")?;
        let _ = result.map_err(|error| format!("{id}: {error}"))?;
        write!(Output::Report, "{}", measurements.report(&rom))?;
    }
    Ok(())
}
