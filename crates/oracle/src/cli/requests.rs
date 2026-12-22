use crate::Streams;
use crate::lsnes::Capture;
use std::num::NonZeroUsize;
use std::path::PathBuf;

#[derive(Debug, PartialEq, Eq)]
pub(super) enum RequestError {
    Invalid(String),
    Compatibility,
    Shard,
}
impl From<String> for RequestError {
    fn from(message: String) -> Self {
        Self::Invalid(message)
    }
}

impl From<&str> for RequestError {
    fn from(message: &str) -> Self {
        Self::Invalid(message.to_owned())
    }
}

impl std::fmt::Display for RequestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Invalid(message) => f.write_str(message),
            Self::Compatibility => f.write_str("incompatible options"),
            Self::Shard => f.write_str("--shard I/N requires N > 0 and I < N"),
        }
    }
}

pub(super) struct Shard {
    index: usize,
    count: NonZeroUsize,
}
impl Default for Shard {
    fn default() -> Self {
        Self {
            index: 0,
            count: NonZeroUsize::MIN,
        }
    }
}
impl Shard {
    fn new(index: usize, count: usize) -> Result<Self, RequestError> {
        let total = NonZeroUsize::new(count).ok_or(RequestError::Shard)?;
        if index >= total.get() {
            return Err(RequestError::Shard);
        }
        Ok(Self {
            index,
            count: total,
        })
    }
    pub(super) fn includes(&self, position: usize) -> bool {
        position % self.count == self.index
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum MovieStart {
    PowerOn,
    InitialMovie(PathBuf),
    Saved { state: PathBuf, frame: usize },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SeedReport {
    Summary,
    Ranges,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LagComparison {
    Full,
    Positions,
}

pub(super) struct MovieRequest {
    pub rom: PathBuf,
    pub inputs: PathBuf,
    pub frames: Option<usize>,
    pub seeds: Option<(PathBuf, PathBuf)>,
    pub streams: Option<Streams>,
    pub seed_report: SeedReport,
    pub lag_log: Option<PathBuf>,
    pub watch: Option<(usize, usize)>,
    pub trace: Option<(usize, usize, Vec<u32>)>,
    pub lag_comparison: LagComparison,
    pub native: Vec<(PathBuf, PathBuf)>,
    pub capture: Capture,
    pub start: MovieStart,
    pub cutting: Option<(u64, PathBuf)>,
    pub from_ladder: Option<PathBuf>,
}
pub(super) struct CorpusRequest {
    pub rom: PathBuf,
    pub lock: PathBuf,
    pub bundle: PathBuf,
    pub only: Vec<String>,
    pub limit: usize,
    pub shard: Shard,
    pub watched: Vec<usize>,
    pub watched_pcs: Vec<u32>,
    pub capture: Capture,
    pub cache: Option<PathBuf>,
}
type Options<'a> = std::slice::Iter<'a, String>;

fn required<'a>(options: &mut Options<'a>, usage: &str) -> Result<&'a str, RequestError> {
    options
        .next()
        .map(String::as_str)
        .ok_or_else(|| RequestError::Invalid(usage.to_owned()))
}

fn number<T: std::str::FromStr>(options: &mut Options<'_>, usage: &str) -> Result<T, RequestError> {
    required(options, usage)?
        .parse()
        .map_err(|_| RequestError::Invalid(usage.to_owned()))
}

fn paths(options: &mut Options<'_>, usage: &str) -> Result<(PathBuf, PathBuf), RequestError> {
    let first = required(options, usage)?;
    let second = required(options, usage)?;
    Ok((first.into(), second.into()))
}

fn movie_start(options: &mut Options<'_>) -> Result<MovieStart, RequestError> {
    let state = required(options, "--from STATE FRAME")?.into();
    let frame = number(options, "--from STATE FRAME")?;
    Ok(MovieStart::Saved { state, frame })
}

fn ladder_cut(options: &mut Options<'_>) -> Result<(u64, PathBuf), RequestError> {
    let every = number(options, "--ladder N DIR")?;
    let directory = required(options, "--ladder N DIR")?.into();
    if every == 0 {
        return Err(RequestError::Invalid(
            "--ladder N DIR: N is at least 1".to_owned(),
        ));
    }
    Ok((every, directory))
}

fn trace_cut(options: &mut Options<'_>) -> Result<(usize, usize, Vec<u32>), RequestError> {
    const USAGE: &str = "--trace FROM TO PC,...";
    let from = number(options, USAGE)?;
    let to = number(options, USAGE)?;
    let pcs = required(options, USAGE)?
        .split(',')
        .map(|pc| hex_pc(pc).ok_or_else(|| RequestError::Invalid(format!("--trace: {pc}"))))
        .collect::<Result<_, _>>()?;
    Ok((from, to, pcs))
}

impl MovieRequest {
    pub(super) fn parse(arguments: &[String]) -> Result<Self, RequestError> {
        let [rom, inputs, rest @ ..] = arguments else {
            return Err(RequestError::Invalid("movie ROM INPUTS [--frames N] [--seeds TABLE DIR] [--ranges] [--lag-log LOG] [--watch FROM EVERY] [--trace FROM TO PC,...] [--positions-only] [--streams] [--ppu] [--native-seeds TABLE DIR]... [--no-memories] [--from STATE FRAME | --initial-movie LSMV] [--ladder N DIR] [--from-ladder DIR]".to_owned()));
        };
        let mut request = Self {
            rom: rom.into(),
            inputs: inputs.into(),
            frames: None,
            seeds: None,
            streams: None,
            seed_report: SeedReport::Summary,
            lag_log: None,
            watch: None,
            trace: None,
            lag_comparison: LagComparison::Full,
            native: Vec::new(),
            capture: Capture::Full,
            start: MovieStart::PowerOn,
            cutting: None,
            from_ladder: None,
        };
        let mut options = rest.iter();
        while let Some(option) = options.next() {
            request.option(option, &mut options)?;
        }
        if request.from_ladder.is_some()
            && (request.native.is_empty() || matches!(request.start, MovieStart::InitialMovie(_)))
        {
            return Err(RequestError::Compatibility);
        }
        Ok(request)
    }

    fn option(&mut self, option: &str, options: &mut Options<'_>) -> Result<(), RequestError> {
        match option {
            "--frames" => self.frames = Some(number(options, "--frames N")?),
            "--seeds" => self.seeds = Some(paths(options, "--seeds TABLE DIR")?),
            "--native-seeds" => self
                .native
                .push(paths(options, "--native-seeds TABLE DIR")?),
            "--from" if !matches!(self.start, MovieStart::InitialMovie(_)) => {
                self.start = movie_start(options)?;
            }
            "--initial-movie" if !matches!(self.start, MovieStart::Saved { .. }) => {
                self.start =
                    MovieStart::InitialMovie(required(options, "--initial-movie LSMV")?.into());
            }
            "--from" | "--initial-movie" => return Err(RequestError::Compatibility),
            "--ladder" => self.cutting = Some(ladder_cut(options)?),
            "--from-ladder" => {
                self.from_ladder = Some(required(options, "--from-ladder DIR")?.into());
            }
            "--streams" => self.streams = Some(Streams::PpuAndApuLog),
            "--ppu" => {
                let _ = self.streams.get_or_insert(Streams::Ppu);
            }
            "--no-memories" => self.capture = Capture::Registers,
            "--ranges" => self.seed_report = SeedReport::Ranges,
            "--positions-only" => self.lag_comparison = LagComparison::Positions,
            "--watch" => {
                const USAGE: &str = "--watch FROM EVERY";
                self.watch = Some((number(options, USAGE)?, number(options, USAGE)?));
            }
            "--trace" => self.trace = Some(trace_cut(options)?),
            "--lag-log" => self.lag_log = Some(required(options, "--lag-log LOG")?.into()),
            other => return Err(RequestError::Invalid(format!("unknown option {other}"))),
        }
        Ok(())
    }
}

fn shard_option(options: &mut Options<'_>) -> Result<Shard, RequestError> {
    let usage = "--shard I/N";
    let (index, count) = required(options, usage)?
        .split_once('/')
        .ok_or_else(|| RequestError::Invalid(usage.to_owned()))?;
    Shard::new(
        index.parse().map_err(|_| RequestError::Shard)?,
        count.parse().map_err(|_| RequestError::Shard)?,
    )
}

fn watched_words(list: &str, watched: &mut Vec<usize>) -> Result<(), RequestError> {
    for address in list.split(',') {
        let offset = usize::from_str_radix(address.trim_start_matches('$'), 16)
            .ok()
            .filter(|&offset| offset < 0x1_ffff)
            .ok_or_else(|| RequestError::Invalid(format!("--watch-words: {address}")))?;
        watched.push(offset);
    }
    Ok(())
}

fn hex_pc(digits: &str) -> Option<u32> {
    u32::from_str_radix(digits, 16)
        .ok()
        .filter(|&pc| crate::lsnes::is_pc(pc))
}

#[must_use]
pub fn watch_pc(address: &str) -> Option<u32> {
    let digits = address.strip_prefix('$').unwrap_or(address);
    let Some((bank, offset)) = digits.split_once(':') else {
        return hex_pc(digits);
    };
    if bank.strip_prefix('+').unwrap_or(bank).len() != 2 || offset.len() != 4 {
        return None;
    }
    hex_pc(&format!("{bank}{offset}"))
}

fn watched_pcs(list: &str, watched: &mut Vec<u32>) -> Result<(), RequestError> {
    for address in list.split(',') {
        let pc = watch_pc(address)
            .ok_or_else(|| RequestError::Invalid(format!("--watch-pcs: {address}")))?;
        watched.push(pc);
    }
    Ok(())
}

impl CorpusRequest {
    pub(super) fn parse(arguments: &[String]) -> Result<Self, RequestError> {
        let [rom, lock, bundle, rest @ ..] = arguments else {
            return Err(RequestError::Invalid("corpus ROM LOCK BUNDLE [--only ID]... [--shard I/N] [--limit N] [--watch-words ADDR,...] [--watch-pcs ADDR,...] [--no-memories] [--cache DIR]".to_owned()));
        };
        let mut request = Self {
            rom: rom.into(),
            lock: lock.into(),
            bundle: bundle.into(),
            only: Vec::new(),
            limit: usize::MAX,
            shard: Shard::default(),
            watched: Vec::new(),
            watched_pcs: Vec::new(),
            capture: Capture::Full,
            cache: None,
        };
        let mut options = rest.iter();
        while let Some(option) = options.next() {
            request.option(option, &mut options)?;
        }
        if request.capture == Capture::Registers
            && (request.cache.is_some() || !request.watched.is_empty())
        {
            return Err(RequestError::Compatibility);
        }
        Ok(request)
    }

    fn option(&mut self, option: &str, options: &mut Options<'_>) -> Result<(), RequestError> {
        match option {
            "--only" => self.only.push(required(options, "--only ID")?.to_owned()),
            "--shard" => self.shard = shard_option(options)?,
            "--watch-words" => watched_words(
                required(options, "--watch-words ADDR,...")?,
                &mut self.watched,
            )?,
            "--watch-pcs" => watched_pcs(
                required(options, "--watch-pcs ADDR,...")?,
                &mut self.watched_pcs,
            )?,
            "--limit" => self.limit = number(options, "--limit N")?,
            "--no-memories" => self.capture = Capture::Registers,
            "--cache" => self.cache = Some(required(options, "--cache DIR")?.into()),
            other => return Err(RequestError::Invalid(format!("unknown option {other}"))),
        }
        Ok(())
    }
}
