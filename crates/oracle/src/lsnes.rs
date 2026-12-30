use crate::corpus::{InputPin, RowError};
use crate::lock::Sha256;
use crate::{OracleError, Start, Streams};
pub use oracle_record::lsnes::Capture;
use oracle_record::{Beam, Cut, FrameRecord, Hit, Pad};
use std::io::{self, BufRead, BufReader, ErrorKind, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use winnow::{
    ModalResult, Parser,
    ascii::dec_uint,
    combinator::{alt, opt, preceded},
    stream::AsChar,
    token::take_while,
};

const SERVER: &str = include_str!("../../../tools/oracle/lsnes_server.lua");
const WRAM: usize = 0x2_0000;
const STDERR: &str = "stderr.txt";
const LUA_LOG: &str = "lua.log";
const TRACE_LOG: &str = "trace.log";
const CONFIG: &str = "config";
const DIRECTORY_ATTEMPTS: u32 = 32;
const START_TIMEOUT: Duration = Duration::from_secs(60);
const STEP_TIMEOUT: Duration = Duration::from_secs(30);
const QUIT_TIMEOUT: Duration = Duration::from_secs(5);

#[must_use]
pub fn executable() -> PathBuf {
    match std::env::var_os("SM_LSNES") {
        Some(path) => path.into(),
        None => executable_on_path(),
    }
}

fn executable_on_path() -> PathBuf {
    let found = std::env::var_os("PATH").and_then(|paths| lsnes_on(&paths));
    match found {
        Some(path) => path,
        None => PathBuf::from("lsnes"),
    }
}

fn lsnes_on(paths: &std::ffi::OsStr) -> Option<PathBuf> {
    std::env::split_paths(paths)
        .map(|directory| directory.join("lsnes"))
        .find(|path| path.is_file())
}

pub fn executable_sha256() -> std::io::Result<Sha256> {
    std::fs::read(executable()).map(|bytes| Sha256::of(&bytes))
}

#[derive(Debug, thiserror::Error)]
pub enum Cause {
    #[error("exited")]
    Exited,
    #[error("sent no record in {}s", .0.as_secs())]
    Silent(Duration),
    #[error("took no request: {0}")]
    Request(std::io::Error),
    #[error("reply unreadable: {0}")]
    Reply(std::io::Error),
    #[error("bad record: {0}")]
    Record(String),
}

#[derive(Debug, thiserror::Error)]
#[error("lsnes (pid {pid}) {cause} at step {step}: {report}")]
pub struct EmulatorError {
    pub cause: Cause,
    pub step: u64,
    pub pid: u32,
    pub report: String,
}

pub struct Lsnes {
    child: SessionChild,
    requests: ChildStdin,
    replies: Receiver<std::io::Result<String>>,
    directory: PathBuf,
    record: FrameRecord,
    steps: u64,
    saves: u32,
    raw: Vec<u8>,
    disposal: SessionDirectory,
    pub capture: Capture,
    streams: Option<Streams>,
    next_pad: Option<Pad>,
    trace: Option<Trace>,
}

fn step_request(capture: Capture, pad: Pad, next: Option<Pad>) -> String {
    let payload = match capture {
        Capture::Registers => "registers",
        Capture::Full => "full",
    };
    match next {
        Some(following) => format!("S {:04x} {payload} {:04x}", pad.0, following.0),
        None => format!("S {:04x} {payload}", pad.0),
    }
}

const fn stream_request(streams: Streams) -> &'static str {
    match streams {
        Streams::Ppu => "T ppu",
        Streams::PpuWithApu => "T ppu-and-apu",
    }
}

#[derive(Clone, Copy)]
enum SessionDirectory {
    Remove,
    Retain,
}

struct SessionChild {
    process: Child,
    #[cfg(test)]
    script: tests::ChildScript,
}

impl SessionChild {
    const fn new(process: Child) -> Self {
        Self {
            process,
            #[cfg(test)]
            script: tests::ChildScript::new(),
        }
    }

    fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        #[cfg(test)]
        if matches!(
            self.script.next(tests::ChildOperation::Poll)?,
            tests::ChildAction::Skip
        ) {
            return Ok(None);
        }
        self.process.try_wait()
    }

    fn kill(&mut self) -> io::Result<()> {
        #[cfg(test)]
        if matches!(
            self.script.next(tests::ChildOperation::Kill)?,
            tests::ChildAction::Skip
        ) {
            return Ok(());
        }
        self.process.kill()
    }
}

#[derive(Default)]
struct CleanupReport {
    diagnostics: Vec<String>,
}

impl CleanupReport {
    fn record(&mut self, operation: &str, kind: ErrorKind) {
        self.diagnostics.push(format!("{operation}: {kind:?}"));
    }

    fn stderr(&self, pid: u32) {
        for diagnostic in &self.diagnostics {
            write_cleanup_diagnostic(&mut io::stderr(), &format!("lsnes (pid {pid})"), diagnostic);
        }
    }

    fn status(&self, outcome: Option<ExitStatus>) -> String {
        let status = match outcome {
            Some(exit) => exit.to_string(),
            None => "child exit unconfirmed".to_owned(),
        };
        if self.diagnostics.is_empty() {
            status
        } else {
            format!("{status}; {}", self.diagnostics.join("; "))
        }
    }
}

fn poll_exit(child: &mut SessionChild, grace: Duration) -> io::Result<Option<ExitStatus>> {
    let started = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(Some(status));
        }
        let remaining = grace.saturating_sub(started.elapsed());
        if remaining.is_zero() {
            return Ok(None);
        }
        std::thread::sleep(remaining.min(Duration::from_millis(20)));
    }
}

fn force_exit(
    child: &mut SessionChild,
    grace: Duration,
    report: &mut CleanupReport,
) -> Option<ExitStatus> {
    match child.kill() {
        Ok(()) => match poll_exit(child, grace) {
            Ok(Some(status)) => Some(status),
            Ok(None) => {
                report.record("confirm exit after kill", ErrorKind::TimedOut);
                None
            }
            Err(error) => {
                report.record("confirm exit after kill", error.kind());
                None
            }
        },
        Err(kill_error) => {
            report.record("kill child", kill_error.kind());
            match child.try_wait() {
                Ok(status) => status,
                Err(error) => {
                    report.record("recheck exit after failed kill", error.kind());
                    None
                }
            }
        }
    }
}

fn stop_child(child: &mut SessionChild, report: &mut CleanupReport) -> Option<ExitStatus> {
    match child.try_wait() {
        Ok(Some(status)) => Some(status),
        Ok(None) => force_exit(child, QUIT_TIMEOUT, report),
        Err(error) => {
            report.record("check child exit", error.kind());
            force_exit(child, QUIT_TIMEOUT, report)
        }
    }
}

fn reject_child(child: &mut SessionChild) -> OracleError {
    let mut report = CleanupReport::default();
    if stop_child(child, &mut report).is_none() {
        report.record("child exit unconfirmed", ErrorKind::Other);
    }
    report.stderr(child.process.id());
    OracleError::Rom
}

fn write_cleanup_diagnostic(sink: &mut impl Write, owner: &str, diagnostic: &str) {
    if writeln!(sink, "{owner} cleanup: {diagnostic}").is_err() {}
}

fn remove_session_directory(directory: &Path) -> io::Result<()> {
    match std::fs::remove_dir_all(directory) {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

impl SessionDirectory {
    fn from_environment() -> Self {
        match std::env::var_os("SM_LSNES_KEEP") {
            Some(_) => Self::Retain,
            None => Self::Remove,
        }
    }
}

#[derive(Clone, Copy)]
enum TraceDetail {
    Beam,
    Memory,
}

#[derive(PartialEq, Eq)]
enum TraceStart {
    FirstCut,
    DiscardUntilReturn,
}

struct Trace {
    log: PathBuf,
    read: u64,
    rti: u32,
    detail: TraceDetail,
    carried: Vec<Hit>,
    start: TraceStart,
}

#[derive(Debug, PartialEq, Eq)]
enum TraceLine {
    Hit(Hit),
    Cut,
}

impl Trace {
    const fn new(log: PathBuf, rti: u32, peek: Option<u32>, start: TraceStart) -> Self {
        Self {
            log,
            read: 0,
            rti,
            detail: match peek {
                Some(_) => TraceDetail::Memory,
                None => TraceDetail::Beam,
            },
            carried: Vec::new(),
            start,
        }
    }

    fn configure(&self, command: &mut Command, watch: &[u32], peek: Option<u32>) {
        let list: Vec<String> = watch
            .iter()
            .chain([&self.rti])
            .map(|address| format!("{address:06x}"))
            .collect();
        let _ = command
            .env("OH_TRACE", list.join(","))
            .env("OH_TRACE_LOG", &self.log);
        let _ = match peek {
            Some(address) => command.env("OH_TRACE_PEEK", format!("{address:05x}")),
            None => command.env_remove("OH_TRACE_PEEK"),
        };
    }

    fn parse(line: &str, detail: TraceDetail, rti: u32) -> Option<TraceLine> {
        alt((
            preceded("cut ", cut_number).map(|_| TraceLine::Cut),
            preceded("pc ", trace_hit).verify_map(|hit| traced_hit(hit, detail, rti)),
        ))
        .parse(line)
        .ok()
    }

    fn read_line(
        &self,
        reader: &mut BufReader<std::fs::File>,
        text: &mut String,
        number: usize,
    ) -> Result<TraceLine, Cause> {
        text.clear();
        let _ = reader
            .read_line(text)
            .map_err(|error| self.invalid_line(number, &error.to_string()))?;
        let line = text
            .strip_suffix('\n')
            .ok_or_else(|| self.invalid_line(number, "no cut line"))?;
        let trimmed = line.strip_suffix('\r').unwrap_or(line);
        Self::parse(trimmed, self.detail, self.rti)
            .ok_or_else(|| self.invalid_line(number, "invalid trace line"))
    }

    fn invalid_line(&self, number: usize, reason: &str) -> Cause {
        Cause::Record(format!(
            "{}: {reason} at line {} of the cut starting at byte {}",
            self.log.display(),
            number,
            self.read
        ))
    }

    fn read_hits(&mut self) -> Result<Vec<Hit>, Cause> {
        let io = |error: std::io::Error| Cause::Record(error.to_string());
        let file = std::fs::File::open(&self.log).map_err(io)?;
        let mut reader = BufReader::new(file);
        let _ = reader.seek(SeekFrom::Start(self.read)).map_err(io)?;
        let read = (1_usize..)
            .scan(String::new(), |text, number| {
                Some(self.read_line(&mut reader, text, number))
            })
            .map_while(traced_hit_line)
            .collect::<Result<Vec<Hit>, Cause>>()?;
        self.read = reader.stream_position().map_err(io)?;
        Ok(read)
    }

    fn take(&mut self, cut: Cut) -> Result<Vec<Hit>, Cause> {
        let read = self.read_hits()?;
        let discarded = read
            .iter()
            .position(|hit| self.start == TraceStart::DiscardUntilReturn && hit.pc == self.rti)
            .and_then(|first| read.split_at_checked(first.strict_add(1)));
        let after_return = match discarded {
            Some((_, after)) => {
                self.start = TraceStart::FirstCut;
                after
            }
            None => read.as_slice(),
        };
        let lines = match after_return.split_first() {
            Some((hit, rest)) if hit.pc == self.rti && hit.beam.v >= BOUNDARY_LINE => rest,
            _ => after_return,
        };
        let returned = match cut {
            Cut::NmiReturn(_) => lines.iter().rposition(|hit| hit.pc == self.rti),
            Cut::VblankWithoutNmi | Cut::NmiStillRunning { .. } => None,
        };
        let delivered_end = match returned {
            Some(at) => at.strict_add(1),
            None => lines.len(),
        };
        let rti = self.rti;
        let hits: Vec<Hit> = std::mem::take(&mut self.carried)
            .into_iter()
            .chain(
                lines
                    .iter()
                    .take(delivered_end)
                    .copied()
                    .filter(|hit| hit.pc != rti),
            )
            .collect();
        self.carried = lines.iter().skip(delivered_end).copied().collect();
        Ok(hits)
    }
}

fn spawn(mut command: Command, directory: &Path) -> Result<Child, OracleError> {
    command
        .current_dir(directory)
        .env("OH_RECORD", directory.join("record.bin"))
        .env("OH_LOG", directory.join(LUA_LOG))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|_| OracleError::Rom)
}

fn traced_hit(
    TraceHit { pc, beam, peek }: TraceHit,
    detail: TraceDetail,
    rti: u32,
) -> Option<TraceLine> {
    let captured = match peek {
        Some(value) => value.to_be_bytes(),
        None => unpeeked(detail, pc, rti)?,
    };
    Some(TraceLine::Hit(Hit {
        pc,
        beam,
        peek: captured,
    }))
}

const fn unpeeked(detail: TraceDetail, pc: u32, rti: u32) -> Option<[u8; 4]> {
    if matches!(detail, TraceDetail::Beam) || pc == rti {
        Some([0; 4])
    } else {
        None
    }
}

fn start_from(
    command: &mut Command,
    directory: &Path,
    start: Start,
) -> Result<TraceStart, OracleError> {
    match start {
        Start::PowerOn => {
            let _ = command.env_remove("OH_START");
            Ok(TraceStart::FirstCut)
        }
        Start::InitialMovie(movie) => {
            let path = directory.join("initial.lsmv");
            std::fs::write(&path, movie).map_err(|_| OracleError::State)?;
            let _ = command.arg(&path).env_remove("OH_START");
            Ok(TraceStart::FirstCut)
        }
        Start::State(state) => {
            let path = directory.join("start.lss");
            std::fs::write(&path, state).map_err(|_| OracleError::State)?;
            let _ = command.env("OH_START", &path);
            Ok(TraceStart::DiscardUntilReturn)
        }
    }
}

fn cut_number(input: &mut &str) -> ModalResult<u64> {
    dec_uint.parse_next(input)
}

struct TraceHit {
    pc: u32,
    beam: Beam,
    peek: Option<u32>,
}

const fn hex_word(digits: &str) -> Result<u32, std::num::ParseIntError> {
    u32::from_str_radix(digits, 16)
}

fn trace_hit(input: &mut &str) -> ModalResult<TraceHit> {
    let hex = |size| take_while(size, AsChar::is_hex_digit).try_map(hex_word);
    let pc = hex(6).parse_next(input)?;
    let v = preceded(' ', dec_uint).parse_next(input)?;
    let h = preceded(' ', dec_uint).parse_next(input)?;
    let peek = opt(preceded(' ', hex(8))).parse_next(input)?;
    Ok(TraceHit {
        pc,
        beam: Beam { v, h },
        peek,
    })
}

const BOUNDARY_LINE: u16 = 241;

const EPILOGUE: [u8; 6] = [0x7A, 0xFA, 0x68, 0x2B, 0xAB, 0x40];

const NMI_ENTRY_PREFIX: [u8; 3] = [0xC2, 0x30, 0x5C];

fn rom_byte(rom: &[u8], address: u32) -> Option<u8> {
    let offset = (((address >> 16) & 0x7F) << 15) | (address & 0x7FFF);
    usize::try_from(offset)
        .ok()
        .and_then(|index| rom.get(index))
        .copied()
}

fn has_epilogue(rom: &[u8], at: u32) -> bool {
    EPILOGUE
        .iter()
        .zip(at..)
        .all(|(&value, address)| rom_byte(rom, address) == Some(value))
}

fn nmi_rti(rom: &[u8]) -> Option<u32> {
    let vector = u32::from(rom_byte(rom, 0xFFEA)?) | (u32::from(rom_byte(rom, 0xFFEB)?) << 8);
    let entry: Vec<u8> = (0..6)
        .map(|at| rom_byte(rom, vector.checked_add(at)?))
        .collect::<Option<Vec<u8>>>()?;
    let &[low, high, bank] = entry.strip_prefix(&NMI_ENTRY_PREFIX)? else {
        return None;
    };
    let handler = u32::from(low) | (u32::from(high) << 8) | (u32::from(bank) << 16);
    let span = u32::try_from(0x200_usize.checked_sub(EPILOGUE.len())?).ok()?;
    let mut found = (handler..handler.checked_add(span)?).filter(|&at| has_epilogue(rom, at));
    let at = found.next()?;
    let last = u32::try_from(EPILOGUE.len().checked_sub(1)?).ok()?;
    match found.next() {
        Some(_) => None,
        None => at.checked_add(last),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WramWord {
    pub offset: u32,
    pub value: u16,
}

impl core::str::FromStr for WramWord {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let bad = || format!("{text}: expected OFFSET=VALUE in hexadecimal");
        let (offset, value) = text.split_once('=').ok_or_else(bad)?;
        let address = hex_word(offset).ok().ok_or_else(bad)?;
        let word = u16::from_str_radix(value, 16).ok().ok_or_else(bad)?;
        if matches!(usize::try_from(address), Ok(index) if index < WRAM.strict_sub(1)) {
            Ok(Self {
                offset: address,
                value: word,
            })
        } else {
            Err(format!("{text}: the word lies outside work RAM"))
        }
    }
}

impl WramWord {
    pub fn read(self, wram: &[u8]) -> u16 {
        const { assert!(usize::BITS >= u32::BITS) };
        match usize::try_from(self.offset)
            .ok()
            .and_then(|at| wram.get(at..))
        {
            Some(&[low, high, ..]) => u16::from_le_bytes([low, high]),
            Some(_) | None => 0,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct NativeSeed {
    pub state: Vec<u8>,
    pub words: Vec<WramWord>,
}

#[derive(Clone, Copy)]
struct SeedPins {
    state: Sha256,
    words: Option<Sha256>,
}

impl NativeSeed {
    fn words_path(path: &Path) -> PathBuf {
        path.with_extension("words")
    }

    pub fn read(path: &Path) -> Result<Self, String> {
        Self::read_checked(path, None).map_err(|error| error.to_string())
    }

    pub(crate) fn read_pinned(
        path: &Path,
        state: Sha256,
        words: Option<Sha256>,
    ) -> Result<Self, RowError> {
        Self::read_checked(path, Some(SeedPins { state, words }))
    }

    fn read_checked(path: &Path, pins: Option<SeedPins>) -> Result<Self, RowError> {
        let state = std::fs::read(path)
            .map_err(|error| format!("native seed {}: {error}", path.display()))?;
        if matches!(pins, Some(expected) if Sha256::of(&state) != expected.state) {
            Err(RowError::Pin(InputPin::Seed))
        } else {
            Ok(())
        }?;
        let words_path = Self::words_path(path);
        let bytes = match std::fs::read(&words_path) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(format!("{}: {error}", words_path.display())),
        }?;
        if matches!(pins, Some(expected) if bytes.as_deref().map(Sha256::of) != expected.words) {
            Err(RowError::Pin(InputPin::SeedWords))
        } else {
            Ok(())
        }?;
        let words = match bytes {
            Some(contents) => {
                let text = std::str::from_utf8(&contents)
                    .map_err(|error| format!("{}: {error}", words_path.display()))?;
                text.lines()
                    .filter(|line| !line.is_empty())
                    .map(str::parse)
                    .collect::<Result<Vec<WramWord>, String>>()
                    .map_err(|error| format!("{}: {error}", words_path.display()))?
            }
            None => Vec::new(),
        };
        Ok(Self { state, words })
    }

    pub fn write(&self, path: &Path) -> Result<(), String> {
        let words = self
            .words
            .iter()
            .map(|word| format!("{:04X}={:04X}\n", word.offset, word.value))
            .collect::<Vec<String>>()
            .concat();
        let words_path = Self::words_path(path);
        std::fs::write(path, &self.state)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        std::fs::write(&words_path, words)
            .map_err(|error| format!("{}: {error}", words_path.display()))
    }

    pub fn apply(&self, lsnes: &mut Lsnes) -> Result<(), OracleError> {
        for &word in &self.words {
            lsnes.write_wram(word)?;
        }
        Ok(())
    }
}

#[must_use]
pub fn oracle() -> crate::lock::Oracle {
    crate::lock::Oracle {
        emulator: String::from("lsnes-bsnes"),
        version: String::from("rr2-beta23 (bsnes v085)"),
        server: server_sha256(),
        fixes: Vec::new(),
    }
}

fn traced_hit_line(line: Result<TraceLine, Cause>) -> Option<Result<Hit, Cause>> {
    match line {
        Ok(TraceLine::Hit(hit)) => Some(Ok(hit)),
        Ok(TraceLine::Cut) => None,
        Err(cause) => Some(Err(cause)),
    }
}

pub(crate) const fn is_pc(address: u32) -> bool {
    address <= 0xff_ffff
}

fn forward_replies(
    stdout: std::process::ChildStdout,
    sender: &mpsc::Sender<std::io::Result<String>>,
) {
    for line in BufReader::new(stdout).lines() {
        if sender.send(line).is_err() {
            break;
        }
    }
}

fn announced_size(
    replies: &Receiver<std::io::Result<String>>,
    waited: Duration,
) -> Result<usize, Cause> {
    let started = Instant::now();
    loop {
        let line = match replies.recv_timeout(waited.saturating_sub(started.elapsed())) {
            Ok(reply) => reply.map_err(Cause::Reply),
            Err(RecvTimeoutError::Disconnected) => Err(Cause::Exited),
            Err(RecvTimeoutError::Timeout) => Err(Cause::Silent(waited)),
        }?;
        if let Some(size) = size_announced(&line) {
            return dec_uint::<_, usize, winnow::error::EmptyError>
                .parse(size)
                .map_err(|_| Cause::Record(format!("announced {line}")));
        }
    }
}

fn size_announced(line: &str) -> Option<&str> {
    match line {
        "R" => Some(""),
        _ => line.strip_prefix("R "),
    }
}

const ROM_FILE: &str = "game.sfc";
const SERVER_FILE: &str = "server.lua";

fn require_pcs(watch: &[u32]) -> Result<(), OracleError> {
    if watch.iter().copied().all(is_pc) {
        Ok(())
    } else {
        Err(OracleError::Watch)
    }
}

fn session_files(rom: &[u8]) -> Result<PathBuf, OracleError> {
    let directory = create_session_directory(&std::env::temp_dir(), SystemTime::now())
        .map_err(|_| OracleError::Rom)?;
    std::fs::write(directory.join(ROM_FILE), rom).map_err(|_| OracleError::Rom)?;
    std::fs::write(directory.join(SERVER_FILE), SERVER).map_err(|_| OracleError::Rom)?;
    Ok(directory)
}

fn create_session_directory(parent: &Path, now: SystemTime) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(parent)?;
    let elapsed = match now.duration_since(UNIX_EPOCH) {
        Ok(elapsed) => elapsed.as_nanos().to_string(),
        Err(error) => format!("-{}", error.duration().as_nanos()),
    };
    let prefix = format!("oracle-lsnes-{}-{elapsed}", std::process::id());
    (0..DIRECTORY_ATTEMPTS)
        .map(|attempt| parent.join(format!("{prefix}-{attempt}")))
        .find_map(create_session)
        .ok_or_else(directory_names_exhausted)?
}

fn directory_names_exhausted() -> std::io::Error {
    std::io::Error::new(
        ErrorKind::AlreadyExists,
        "exhausted lsnes session directory names",
    )
}

fn create_session(path: PathBuf) -> Option<std::io::Result<PathBuf>> {
    match std::fs::create_dir(&path) {
        Ok(()) => Some(Ok(path)),
        Err(error) if error.kind() == ErrorKind::AlreadyExists => None,
        Err(error) => Some(Err(error)),
    }
}

fn log_tail(path: &Path) -> String {
    match std::fs::read(path) {
        Ok(bytes) => last_lines(&bytes),
        Err(error) if error.kind() == ErrorKind::NotFound => "[missing]".into(),
        Err(error) => format!("[unreadable: {error}]"),
    }
}

const LOG_TAIL_LINES: usize = 20;

fn last_lines(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        "[empty]".into()
    } else {
        let text = String::from_utf8_lossy(bytes);
        let lines: Vec<&str> = text.lines().collect();
        let tail = match lines.last_chunk::<LOG_TAIL_LINES>() {
            Some(tail) => tail.as_slice(),
            None => lines.as_slice(),
        };
        tail.join("\n")
    }
}

impl Lsnes {
    pub const fn capture_as(&mut self, capture: Capture) {
        self.capture = capture;
    }

    pub fn open_watching(rom: &[u8], start: Start, addresses: &[u32]) -> Result<Self, OracleError> {
        Self::spawn(rom, start, addresses, None)
    }

    pub(crate) fn open_measuring(
        rom: &[u8],
        start: Start,
        addresses: &[u32],
        peek: u32,
    ) -> Result<Self, OracleError> {
        Self::spawn(rom, start, addresses, Some(peek))
    }

    fn spawn(
        rom: &[u8],
        start: Start,
        watch: &[u32],
        peek: Option<u32>,
    ) -> Result<Self, OracleError> {
        require_pcs(watch)?;
        let directory = session_files(rom)?;
        let mut command = Command::new(executable());
        let rom_option = match &start {
            Start::InitialMovie(_) => "--rom-a",
            Start::PowerOn | Start::State(_) => "--rom",
        };
        let trace_start = start_from(&mut command, &directory, start)?;
        let stderr = std::fs::File::create(directory.join(STDERR)).map_err(|_| OracleError::Rom)?;
        let config = directory.join(CONFIG);
        std::fs::create_dir_all(&config).map_err(|_| OracleError::Rom)?;
        let trace = if watch.is_empty() {
            None
        } else {
            let rti = nmi_rti(rom).ok_or(OracleError::Rom)?;
            let trace = Trace::new(directory.join(TRACE_LOG), rti, peek, trace_start);
            trace.configure(&mut command, watch, peek);
            Some(trace)
        };
        let rom_path = directory.join(ROM_FILE);
        let _ = command
            .arg(format!("{rom_option}={}", rom_path.display()))
            .arg(format!("--lua={}", directory.join(SERVER_FILE).display()))
            .arg("--unpause")
            .env("HOME", &config)
            .env("XDG_CONFIG_HOME", &config)
            .stderr(stderr);
        Self::launch(
            command,
            directory,
            trace,
            SessionDirectory::from_environment(),
        )
    }

    fn launch(
        command: Command,
        directory: PathBuf,
        trace: Option<Trace>,
        disposal: SessionDirectory,
    ) -> Result<Self, OracleError> {
        let mut process = spawn(command, &directory)?;
        let stdin_pipe = process.stdin.take();
        let stdout_pipe = process.stdout.take();
        let mut child = SessionChild::new(process);
        let Some(requests) = stdin_pipe else {
            return Err(reject_child(&mut child));
        };
        let Some(stdout) = stdout_pipe else {
            return Err(reject_child(&mut child));
        };
        let (sender, replies) = mpsc::channel();
        let _ = std::thread::spawn(move || forward_replies(stdout, &sender));
        Ok(Self {
            child,
            requests,
            replies,
            directory,
            record: oracle_record::lsnes::blank(),
            steps: 0,
            saves: 0,
            raw: Vec::new(),
            disposal,
            capture: Capture::Full,
            streams: None,
            next_pad: None,
            trace,
        })
    }

    fn send(&mut self, line: &str) -> Result<(), OracleError> {
        writeln!(self.requests, "{line}")
            .and_then(|()| self.requests.flush())
            .map_err(|error| self.fail(Cause::Request(error)))
    }

    pub const fn preview(&mut self, next: Pad) {
        self.next_pad = Some(next);
    }

    pub fn record_streams(&mut self, streams: Streams) -> Result<(), OracleError> {
        self.send(stream_request(streams))?;
        self.streams = Some(streams);
        Ok(())
    }

    pub fn request_save(&mut self) -> Result<PathBuf, OracleError> {
        self.saves = self.saves.strict_add(1);
        let path = self.directory.join(format!("state-{}.lss", self.saves));
        self.send(&format!("V {}", path.display()))?;
        Ok(path)
    }

    pub fn write_wram(&mut self, edit: WramWord) -> Result<(), OracleError> {
        self.send(&format!("W {:x} {:x}", edit.offset, edit.value))
    }

    fn fail(&mut self, cause: Cause) -> OracleError {
        self.disposal = SessionDirectory::Retain;
        let mut cleanup = CleanupReport::default();
        let status = stop_child(&mut self.child, &mut cleanup);
        OracleError::Lsnes(EmulatorError {
            cause,
            step: self.steps,
            pid: self.child.process.id(),
            report: self.exit_report(&cleanup.status(status)),
        })
    }

    fn exit_report(&self, status: &str) -> String {
        let tail = |name: &str| log_tail(&self.directory.join(name));
        format!(
            "{status}; directory {}\nLua log:\n{}\nstderr:\n{}\nlsnes.log:\n{}",
            self.directory.display(),
            tail(LUA_LOG),
            tail(STDERR),
            tail("lsnes.log")
        )
    }

    pub fn raw(&self) -> &[u8] {
        &self.raw
    }

    fn decode(&mut self, bytes: &[u8]) -> Result<(), Cause> {
        oracle_record::lsnes::decode_selected(bytes, &mut self.record, self.capture, self.streams)
            .map_err(|error| Cause::Record(error.to_string()))
    }

    pub fn open(rom: &[u8], start: Start) -> Result<Self, OracleError> {
        Self::spawn(rom, start, &[], None)
    }

    pub fn step(&mut self, pad: Pad) -> Result<&FrameRecord, OracleError> {
        let request = step_request(self.capture, pad, self.next_pad.take());
        self.send(&request)?;
        let waited = if self.steps == 0 {
            START_TIMEOUT
        } else {
            STEP_TIMEOUT
        };
        let size = announced_size(&self.replies, waited).map_err(|cause| self.fail(cause))?;
        let bytes = match std::fs::read(self.directory.join("record.bin")) {
            Ok(bytes) if bytes.len() == size => Ok(bytes),
            Ok(bytes) => Err(Cause::Record(format!(
                "{} bytes, announced {size}",
                bytes.len()
            ))),
            Err(error) => Err(Cause::Record(error.to_string())),
        }
        .map_err(|cause| self.fail(cause))?;
        self.decode(&bytes).map_err(|cause| self.fail(cause))?;
        if let Some(trace) = self.trace.as_mut() {
            let hits = trace
                .take(self.record.cut)
                .map_err(|cause| self.fail(cause))?;
            self.record.record_hits(hits);
        }
        self.raw = bytes;
        self.record.renumber(self.steps);
        self.steps = self.steps.strict_add(1);
        Ok(&self.record)
    }

    fn quit_child(&mut self, grace: Duration, report: &mut CleanupReport) -> Option<ExitStatus> {
        match self.child.try_wait() {
            Ok(Some(status)) => Some(status),
            Ok(None) => self.request_quit(grace, report),
            Err(error) => {
                report.record("check child exit before quit", error.kind());
                self.request_quit(grace, report)
            }
        }
    }

    fn request_quit(&mut self, grace: Duration, report: &mut CleanupReport) -> Option<ExitStatus> {
        if let Err(error) = writeln!(self.requests, "Q").and_then(|()| self.requests.flush()) {
            report.record("send quit request", error.kind());
        }
        match poll_exit(&mut self.child, grace) {
            Ok(Some(status)) => Some(status),
            Ok(None) => force_exit(&mut self.child, grace, report),
            Err(error) => {
                report.record("check child exit after quit", error.kind());
                force_exit(&mut self.child, grace, report)
            }
        }
    }

    fn cleanup(&mut self, grace: Duration) -> CleanupReport {
        let mut report = CleanupReport::default();
        if self.quit_child(grace, &mut report).is_none() {
            self.disposal = SessionDirectory::Retain;
            report.record("child exit unconfirmed", ErrorKind::Other);
        }
        let removal = match self.disposal {
            SessionDirectory::Remove => remove_session_directory(&self.directory),
            SessionDirectory::Retain => Ok(()),
        };
        if let Err(error) = removal {
            report.record("remove session directory", error.kind());
        }
        report
    }
}

impl Drop for Lsnes {
    fn drop(&mut self) {
        self.cleanup(QUIT_TIMEOUT).stderr(self.child.process.id());
    }
}

pub fn server_sha256() -> Sha256 {
    Sha256::of(SERVER.as_bytes())
}

#[cfg(test)]
mod tests;

#[cfg(test)]
pub(crate) mod protocol_tests;
