use crate::codec::CodecError;
use crate::lean::{self, LEAN_HEAD};
use crate::lock::{Frame, FrameCount, Row, RowId, Sha256};
use crate::{Beam, Cut, FrameRecord, Hit, NmiKind};
use core::fmt;
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use winnow::{
    ModalResult, Parser,
    ascii::dec_uint,
    combinator::preceded,
    error::ContextError,
    token::{any, rest},
};

const INDEX_FILE: &str = "lean.txt";
const RECORDS_FILE: &str = "lean.bin";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CutKind {
    Requested,
    Overrun,
    VblankWithoutNmi,
    NmiStillRunning,
}

impl CutKind {
    #[must_use]
    pub const fn of(cut: Cut) -> Self {
        match cut {
            Cut::NmiReturn(nmi) => match nmi.kind {
                NmiKind::Requested => Self::Requested,
                NmiKind::Overrun => Self::Overrun,
            },
            Cut::VblankWithoutNmi => Self::VblankWithoutNmi,
            Cut::NmiStillRunning { .. } => Self::NmiStillRunning,
        }
    }

    const fn letter(self) -> char {
        match self {
            Self::Requested => 'R',
            Self::Overrun => 'O',
            Self::VblankWithoutNmi => 'V',
            Self::NmiStillRunning => 'S',
        }
    }

    fn from_letter(letter: char) -> Option<Self> {
        [
            Self::Requested,
            Self::Overrun,
            Self::VblankWithoutNmi,
            Self::NmiStillRunning,
        ]
        .into_iter()
        .find(|kind| kind.letter() == letter)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pin {
    SeedRecord,
    SeedWords,
    Pads,
    Frames,
}

#[derive(Debug)]
pub enum CacheError {
    Io {
        path: PathBuf,
        error: std::io::Error,
    },
    Read {
        frame: Frame,
        error: std::io::Error,
    },
    OlderFormat(PathBuf),
    Malformed {
        path: PathBuf,
        line: usize,
    },
    WrongRow(RowId),
    Stale(Pin),
    OutOfRange(Frame),
    Record {
        frame: Frame,
        error: CodecError,
    },
    Mismatch(Frame),
}

impl CacheError {
    #[must_use]
    pub const fn frame(&self) -> Option<Frame> {
        match self {
            &Self::Read { frame, .. }
            | &Self::OutOfRange(frame)
            | &Self::Record { frame, .. }
            | &Self::Mismatch(frame) => Some(frame),
            Self::Io { .. }
            | Self::OlderFormat(_)
            | Self::Malformed { .. }
            | Self::WrongRow(_)
            | Self::Stale(_) => None,
        }
    }
}

impl fmt::Display for CacheError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, error } => write!(f, "{}: {error}", path.display()),
            Self::Read {
                frame: Frame(frame),
                error,
            } => write!(f, "frame {frame}: {error}"),
            Self::OlderFormat(path) => write!(
                f,
                "{}: the cache is in an older format and must be recorded again",
                path.display()
            ),
            Self::Malformed { path, line } => write!(f, "{}:{line}: malformed", path.display()),
            Self::WrongRow(id) => write!(f, "the cache is row {id}'s"),
            Self::Stale(pin) => write!(f, "stale cache: {pin:?} differs from the lock"),
            Self::OutOfRange(Frame(frame)) => write!(f, "frame {frame}: outside the records"),
            Self::Record {
                frame: Frame(frame),
                error,
            } => write!(f, "frame {frame}: {error}"),
            Self::Mismatch(Frame(frame)) => write!(f, "frame {frame}: not the index's record"),
        }
    }
}

impl std::error::Error for CacheError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Recorder {
    pub lsnes: Sha256,
    pub server: Sha256,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    pub frame: Frame,
    pub offset: usize,
    pub length: usize,
    pub cut: CutKind,
}

#[derive(Debug)]
pub struct Cache {
    recorder: Recorder,
    entries: Vec<Entry>,
    records: Records,
    watched: Vec<u32>,
    hits: BTreeMap<u64, Vec<Hit>>,
}

#[derive(Debug)]
struct Records {
    file: File,
    length: usize,
    memories: lean::Memories,
    at: Option<usize>,
}

impl Records {
    fn forget(&mut self) {
        self.memories = lean::Memories::default();
    }

    const fn reached(&mut self, position: usize) {
        self.at = Some(position);
    }

    fn read(&mut self, entry: &Entry, bytes: &mut Vec<u8>) -> Result<FrameRecord, CacheError> {
        let range = CacheError::OutOfRange(entry.frame);
        let start = entry
            .offset
            .checked_add(entry.length)
            .filter(|&end| end <= self.length)
            .and_then(|_| u64::try_from(entry.offset).ok())
            .ok_or(range)?;
        bytes.resize(entry.length, 0);
        self.file
            .seek(SeekFrom::Start(start))
            .and_then(|_| self.file.read_exact(bytes))
            .map_err(|error| CacheError::Read {
                frame: entry.frame,
                error,
            })?;
        let record =
            lean::decode(bytes, &mut self.memories).map_err(|error| CacheError::Record {
                frame: entry.frame,
                error,
            })?;
        if Frame(record.index) != entry.frame || CutKind::of(record.cut) != entry.cut {
            Err(CacheError::Mismatch(entry.frame))
        } else {
            Ok(record)
        }
    }
}

#[derive(Debug, Default)]
struct Hits {
    watched: Vec<u32>,
    hits: BTreeMap<u64, Vec<Hit>>,
}

fn parse_hits(path: &Path, text: &str) -> Result<Hits, CacheError> {
    let mut lines = text.lines().enumerate();
    let watched = lines
        .next()
        .and_then(|(_, line)| line.strip_prefix("# watched "))
        .ok_or_else(|| malformed(path, 1))?
        .split(',')
        .map(|pc| u32::from_str_radix(pc, 16).map_err(|_| malformed(path, 1)))
        .collect::<Result<Vec<u32>, CacheError>>()?;
    let empty = BTreeMap::new();
    let hits = lines
        .filter(|(_, line)| !line.starts_with('#'))
        .try_fold(empty, |hits, (at, row)| with_hit(path, hits, at, row))?;
    Ok(Hits { watched, hits })
}

fn with_hit(
    path: &Path,
    mut hits: BTreeMap<u64, Vec<Hit>>,
    number: usize,
    line: &str,
) -> Result<BTreeMap<u64, Vec<Hit>>, CacheError> {
    let bad = || malformed(path, number.saturating_add(1));
    let HitRow { frame, hit } = HitRow::parse(line).ok_or_else(bad)?;
    hits.entry(frame).or_default().push(hit);
    Ok(hits)
}

struct HitRow {
    frame: u64,
    hit: Hit,
}

impl HitRow {
    fn parse(line: &str) -> Option<Self> {
        let mut fields = line.split(' ');
        let columns = core::array::from_fn(|_| fields.next());
        let [Some(frame), Some(pc), Some(v), Some(h), Some(peek), None] = columns else {
            return None;
        };
        let hit = Hit {
            pc: u32::from_str_radix(pc, 16).ok()?,
            beam: Beam {
                v: v.parse().ok()?,
                h: h.parse().ok()?,
            },
            peek: u32::from_str_radix(peek, 16).ok()?.to_le_bytes(),
        };
        Some(Self {
            frame: frame.parse().ok()?,
            hit,
        })
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Header {
    pub row: RowId,
    pub seed_record: Option<Sha256>,
    pub seed_words: Option<Sha256>,
    pub pads: Sha256,
    pub frames: FrameCount,
    pub recorder: Recorder,
}

impl Header {
    fn validate(&self, row: &Row, entries: usize) -> Result<(), CacheError> {
        if self.row == row.id {
            Ok(())
        } else {
            Err(CacheError::WrongRow(self.row.clone()))
        }?;
        if self.seed_record == row.seed_record {
            Ok(())
        } else {
            Err(CacheError::Stale(Pin::SeedRecord))
        }?;
        if self.seed_words == row.seed_words {
            Ok(())
        } else {
            Err(CacheError::Stale(Pin::SeedWords))
        }?;
        if self.pads == row.pads {
            Ok(())
        } else {
            Err(CacheError::Stale(Pin::Pads))
        }?;
        if self.frames != row.frames || !row.frames.has_frames(entries) {
            Err(CacheError::Stale(Pin::Frames))
        } else {
            Ok(())
        }
    }
}

impl fmt::Display for Header {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let shown = |pin: Option<Sha256>| match pin {
            Some(sha) => sha.to_string(),
            None => "-".to_owned(),
        };
        writeln!(f, "{LEAN_HEAD}")?;
        writeln!(f, "row {}", self.row)?;
        writeln!(f, "seed_record {}", shown(self.seed_record))?;
        writeln!(f, "seed_words {}", shown(self.seed_words))?;
        writeln!(f, "pads {}", self.pads)?;
        writeln!(f, "frames {}", self.frames.0)?;
        writeln!(f, "lsnes {}", self.recorder.lsnes)?;
        writeln!(f, "server {}", self.recorder.server)?;
        writeln!(f, "# frame offset length cut")
    }
}

impl fmt::Display for Entry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} {} {} {}",
            self.frame.0,
            self.offset,
            self.length,
            self.cut.letter()
        )
    }
}

fn entry(input: &mut &str) -> ModalResult<Entry> {
    let (frame, offset, length, cut) = (
        dec_uint.map(Frame),
        preceded(' ', dec_uint),
        preceded(' ', dec_uint),
        preceded(' ', any.verify_map(CutKind::from_letter)),
    )
        .parse_next(input)?;
    Ok(Entry {
        frame,
        offset,
        length,
        cut,
    })
}

fn malformed(path: &Path, line: usize) -> CacheError {
    CacheError::Malformed {
        path: path.to_owned(),
        line,
    }
}

fn index_field<'a, T>(
    path: &Path,
    text: Option<&'a str>,
    line: usize,
    mut value: impl Parser<&'a str, T, ContextError>,
) -> Result<T, CacheError> {
    let content = text.ok_or_else(|| malformed(path, line))?;
    value.parse(content).map_err(|_| malformed(path, line))
}

fn index_version(path: &Path, line: Option<&str>) -> Result<(), CacheError> {
    match line {
        Some(LEAN_HEAD) => Ok(()),
        Some("# sm-decomp record cache lean 1" | "# sm-decomp record cache lean 2") => {
            Err(CacheError::OlderFormat(path.to_owned()))
        }
        _ => Err(malformed(path, 1)),
    }
}

fn parse_pin(text: &str) -> Option<Sha256> {
    Sha256::try_from(text).ok()
}

fn index_header(path: &Path, lines: &mut std::str::Lines<'_>) -> Result<Header, CacheError> {
    index_version(path, lines.next())?;
    let optional = |text: &str| match text {
        "-" => Some(None),
        digits => parse_pin(digits).map(Some),
    };
    Ok(Header {
        row: index_field(
            path,
            lines.next(),
            2,
            preceded("row ", rest.map(|name: &str| RowId(name.to_owned()))),
        )?,
        seed_record: index_field(
            path,
            lines.next(),
            3,
            preceded("seed_record ", rest.verify_map(optional)),
        )?,
        seed_words: index_field(
            path,
            lines.next(),
            4,
            preceded("seed_words ", rest.verify_map(optional)),
        )?,
        pads: index_field(
            path,
            lines.next(),
            5,
            preceded("pads ", rest.verify_map(parse_pin)),
        )?,
        frames: index_field(
            path,
            lines.next(),
            6,
            preceded("frames ", dec_uint.map(FrameCount)),
        )?,
        recorder: index_recorder(path, lines)?,
    })
}

fn index_recorder(path: &Path, lines: &mut std::str::Lines<'_>) -> Result<Recorder, CacheError> {
    Ok(Recorder {
        lsnes: index_field(
            path,
            lines.next(),
            7,
            preceded("lsnes ", rest.verify_map(parse_pin)),
        )?,
        server: index_field(
            path,
            lines.next(),
            8,
            preceded("server ", rest.verify_map(parse_pin)),
        )?,
    })
}

#[derive(Debug)]
struct Index {
    header: Header,
    entries: Vec<Entry>,
}

fn read_index(path: &Path) -> Result<Index, CacheError> {
    let bytes = std::fs::read(path).map_err(|error| CacheError::Io {
        path: path.to_owned(),
        error,
    })?;
    let text = std::str::from_utf8(&bytes).map_err(|error| CacheError::Malformed {
        path: path.to_owned(),
        line: bytes
            .iter()
            .take(error.valid_up_to())
            .filter(|&&byte| byte == b'\n')
            .count()
            .saturating_add(1),
    })?;
    parse_index(path, text)
}

fn parse_index(path: &Path, text: &str) -> Result<Index, CacheError> {
    let mut lines = text.lines();
    let header = index_header(path, &mut lines)?;
    let mut entries = IndexEntries::default();
    for (index, line) in lines.enumerate().filter(|(_, line)| !line.starts_with('#')) {
        entries.push(path, index.saturating_add(9), line)?;
    }
    Ok(Index {
        header,
        entries: entries.rows,
    })
}

#[derive(Default)]
struct IndexEntries {
    rows: Vec<Entry>,
    offset: usize,
}

impl IndexEntries {
    fn push(&mut self, path: &Path, line: usize, text: &str) -> Result<(), CacheError> {
        let parsed = entry.parse(text).map_err(|_| malformed(path, line))?;
        let Frame(frame) = parsed.frame;
        if usize::try_from(frame).ok() == Some(self.rows.len())
            && parsed.offset == self.offset
            && parsed.length != 0
        {
            self.offset = parsed
                .offset
                .checked_add(parsed.length)
                .ok_or_else(|| malformed(path, line))?;
            self.rows.push(parsed);
            Ok(())
        } else {
            Err(malformed(path, line))
        }
    }
}

impl Cache {
    pub fn open(root: &Path, row: &Row) -> Result<Self, CacheError> {
        let directory = root.join(row.id.as_str());
        let Index { header, entries } = read_index(&directory.join(INDEX_FILE))?;
        header.validate(row, entries.len())?;
        let records_path = directory.join(RECORDS_FILE);
        let io = |error| CacheError::Io {
            path: records_path.clone(),
            error,
        };
        let records = File::open(&records_path).map_err(io)?;
        let bytes = records.metadata().map_err(io)?.len();
        let length = usize::try_from(bytes).map_err(|_| CacheError::Io {
            path: records_path.clone(),
            error: std::io::ErrorKind::FileTooLarge.into(),
        })?;
        let hits_path = directory.join("hits.txt");
        let hit_file: Result<Hits, CacheError> = match std::fs::read(&hits_path) {
            Ok(text) => parse_hits(&hits_path, &String::from_utf8_lossy(&text)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Hits::default()),
            Err(error) => Err(CacheError::Io {
                path: hits_path,
                error,
            }),
        };
        let Hits { watched, hits } = hit_file?;
        Ok(Self {
            recorder: header.recorder,
            entries,
            records: Records {
                file: records,
                length,
                memories: lean::Memories::default(),
                at: None,
            },
            watched,
            hits,
        })
    }

    #[must_use]
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    #[must_use]
    pub const fn recorder(&self) -> Recorder {
        self.recorder
    }

    #[must_use]
    pub fn watched(&self) -> &[u32] {
        &self.watched
    }

    #[must_use]
    pub const fn bytes(&self) -> usize {
        self.records.length
    }

    pub fn record(&mut self, frame: Frame) -> Result<FrameRecord, CacheError> {
        let Frame(index) = frame;
        let position = usize::try_from(index)
            .ok()
            .filter(|&position| position < self.entries.len())
            .ok_or(CacheError::OutOfRange(frame))?;
        self.read(position, &mut Vec::new())
    }

    pub fn records(
        &mut self,
    ) -> impl Iterator<Item = Result<(Frame, FrameRecord), CacheError>> + '_ {
        let mut bytes = Vec::new();
        (0..self.entries.len()).map(move |position| {
            let record = self.read(position, &mut bytes)?;
            Ok((Frame(record.index), record))
        })
    }

    fn read(&mut self, position: usize, bytes: &mut Vec<u8>) -> Result<FrameRecord, CacheError> {
        let entry = self
            .entries
            .get(position)
            .ok_or(CacheError::OutOfRange(Frame(u64::MAX)))
            .copied()?;
        let records = &mut self.records;
        let next = records.at.take().and_then(|at| at.checked_add(1));
        let first = if next == Some(position) && !position.is_multiple_of(lean::KEY_INTERVAL) {
            position
        } else {
            records.forget();
            position.saturating_sub(position % lean::KEY_INTERVAL)
        };
        let last = self
            .entries
            .iter()
            .take(position.saturating_add(1))
            .skip(first)
            .try_fold(None, |_, part| records.read(part, bytes).map(Some))?;
        let mut record = last.ok_or(CacheError::OutOfRange(entry.frame))?;
        records.reached(position);
        let Frame(frame) = entry.frame;
        if let Some(hits) = self.hits.get(&frame) {
            record.hits.clone_from(hits);
        }
        Ok(record)
    }
}

#[cfg(test)]
mod tests;
