use crate::lock::{Row, Sha256, Start as LockStart};
use crate::lsnes::{Capture, Lsnes, NativeSeed};
use crate::record::{Cut, FrameRecord, NmiKind, Pad};
use crate::{OracleError, Start, Streams};
use std::path::Path;
use std::time::Instant;

#[derive(Clone, Debug, Default)]
pub struct RowRun {
    pub ticks: u32,
    pub frames: u64,
    pub overrun: u64,
    pub without_nmi: u64,
    pub still_running: u64,
    pub seconds: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputPin {
    Pads,
    Seed,
    SeedWords,
}

impl InputPin {
    pub const fn status(self) -> i32 {
        match self {
            Self::Pads => 65,
            Self::Seed => 66,
            Self::SeedWords => 67,
        }
    }
}

#[derive(Debug)]
pub enum RowError {
    Pin(InputPin),
    Source(String),
    Oracle(OracleError),
    Observation(String),
}

impl core::fmt::Display for RowError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Pin(pin) => write!(f, "not run: {pin:?} pin differs from the lock"),
            Self::Source(reason) => write!(f, "not run: {reason}"),
            Self::Observation(error) => f.write_str(error),
            Self::Oracle(error) => write!(f, "failed: {error}"),
        }
    }
}

impl From<String> for RowError {
    fn from(reason: String) -> Self {
        Self::Source(reason)
    }
}

impl From<OracleError> for RowError {
    fn from(error: OracleError) -> Self {
        Self::Oracle(error)
    }
}

pub struct Sources {
    pads: Vec<Pad>,
    seed: Option<NativeSeed>,
}

impl Sources {
    pub fn read(bundle: &Path, row: &Row) -> Result<Self, RowError> {
        let path = bundle.join("pads").join(format!("{}.pads", row.id));
        let bytes = std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        if Sha256::of(&bytes) != row.pads {
            return Err(RowError::Pin(InputPin::Pads));
        }
        let text =
            std::str::from_utf8(&bytes).map_err(|error| format!("{}: {error}", path.display()))?;
        let pads = crate::inputs::parse(&path, text)?;
        let frames = pads.len().saturating_sub(1);
        if pads.is_empty() || u64::try_from(frames).ok() != Some(row.frames.0) {
            return Err(format!(
                "{}: expected {} frames and a preview pad, got {} pads",
                path.display(),
                row.frames.0,
                pads.len()
            )
            .into());
        }
        let seed = match &row.start {
            LockStart::Seed { capture, index } => Some(NativeSeed::read_pinned(
                &bundle
                    .join("seeds")
                    .join(capture)
                    .join(format!("{index:04}.lss")),
                row.seed_record
                    .ok_or_else(|| "native seed has no pin".to_owned())?,
                row.seed_words,
            )?),
            LockStart::PowerOn if row.seed_record.is_none() && row.seed_words.is_none() => None,
            LockStart::PowerOn => return Err("power-on row has a seed pin".to_owned().into()),
        };
        Ok(Self { pads, seed })
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Observe<'a> {
    pub streams: Option<Streams>,
    pub watch: &'a [u32],
    pub peek: Option<u32>,
    pub capture: Capture,
}

pub fn run_row_with(
    rom: &[u8],
    sources: &Sources,
    observing: &Observe<'_>,
    observe: &mut dyn FnMut(&FrameRecord) -> Result<(), String>,
) -> Result<RowRun, RowError> {
    let start = match &sources.seed {
        Some(seed) => Start::State(seed.state.clone()),
        None => Start::PowerOn,
    };
    let mut oracle = match observing.peek {
        Some(peek) => Lsnes::open_measuring(rom, start, observing.watch, peek),
        None => Lsnes::open_watching(rom, start, observing.watch),
    }?;
    if let Some(seed) = &sources.seed {
        seed.apply(&mut oracle)?;
    }
    oracle.capture = observing.capture;
    if let Some(streams) = observing.streams {
        oracle.record_streams(streams)?;
    }
    let started = Instant::now();
    let mut run = RowRun::default();
    for [pad, next] in sources.pads.array_windows() {
        oracle.preview(*next);
        let record = oracle.step(*pad)?;
        run.frames = run.frames.strict_add(1);
        observe(record).map_err(RowError::Observation)?;
        match record.cut {
            Cut::NmiReturn(nmi) => match nmi.kind {
                NmiKind::Requested => run.ticks = run.ticks.strict_add(1),
                NmiKind::Overrun => run.overrun = run.overrun.strict_add(1),
            },
            Cut::NmiStillRunning { .. } => run.still_running = run.still_running.strict_add(1),
            Cut::VblankWithoutNmi => run.without_nmi = run.without_nmi.strict_add(1),
        }
    }
    run.seconds = started.elapsed().as_secs_f64();
    Ok(run)
}

#[cfg(test)]
mod tests;
