use crate::lock::{Frame, FrameCount, Row, Sha256};
use core::fmt;
use oracle_record::codec::CodecError;
use oracle_record::lean::{self, LEAN_HEAD};
use oracle_record::{Beam, Cut, FrameRecord, Hit, NmiKind};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

const FILES: (&str, &str) = ("lean.txt", "lean.bin");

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

    const fn from_letter(letter: &str) -> Option<Self> {
        match letter.as_bytes() {
            b"R" => Some(Self::Requested),
            b"O" => Some(Self::Overrun),
            b"V" => Some(Self::VblankWithoutNmi),
            b"S" => Some(Self::NmiStillRunning),
            _ => None,
        }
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
    OlderFormat(PathBuf),
    Malformed {
        path: PathBuf,
        line: usize,
    },
    WrongRow(String),
    Stale(Pin),
    OutOfRange(Frame),
    Record {
        frame: Frame,
        error: CodecError,
    },
    Mismatch(Frame),
}

impl fmt::Display for CacheError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, error } => write!(f, "{}: {error}", path.display()),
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
    records: Mutex<Records>,
    records_path: PathBuf,
    bytes: usize,
    watched: Vec<u32>,
    hits: BTreeMap<u64, Vec<Hit>>,
}

#[derive(Debug)]
struct Records {
    file: File,
    memories: lean::Memories,
    at: Option<usize>,
}

type Hits = (Vec<u32>, BTreeMap<u64, Vec<Hit>>);

fn parse_hits(path: &Path, text: &str) -> Result<Hits, CacheError> {
    let malformed = |line: usize| CacheError::Malformed {
        path: path.to_owned(),
        line,
    };
    let mut lines = text.lines().enumerate();
    let watched = lines
        .next()
        .and_then(|(_, line)| line.strip_prefix("# watched "))
        .ok_or_else(|| malformed(1))?
        .split(',')
        .map(|pc| u32::from_str_radix(pc, 16).map_err(|_| malformed(1)))
        .collect::<Result<Vec<_>, _>>()?;
    let mut hits: BTreeMap<u64, Vec<Hit>> = BTreeMap::new();
    for (number, line) in lines.filter(|(_, line)| !line.starts_with('#')) {
        let bad = || malformed(number.saturating_add(1));
        let fields: Vec<&str> = line.split(' ').collect();
        let [frame, pc, v, h, peek] = fields[..] else {
            return Err(bad());
        };
        let hit = Hit {
            pc: u32::from_str_radix(pc, 16).map_err(|_| bad())?,
            beam: Beam {
                v: v.parse().map_err(|_| bad())?,
                h: h.parse().map_err(|_| bad())?,
            },
            peek: u32::from_str_radix(peek, 16)
                .map_err(|_| bad())?
                .to_le_bytes(),
        };
        hits.entry(frame.parse().map_err(|_| bad())?)
            .or_default()
            .push(hit);
    }
    Ok((watched, hits))
}

struct Index {
    row: String,
    seed_record: Option<Sha256>,
    seed_words: Option<Sha256>,
    pads: Sha256,
    frames: FrameCount,
    recorder: Recorder,
    entries: Vec<Entry>,
}

fn parse_index(path: &Path, text: &str) -> Result<Index, CacheError> {
    let mut lines = text.lines().enumerate();
    let mut next = |key: &str| -> Result<String, CacheError> {
        let (number, line) = lines.next().ok_or_else(|| CacheError::Malformed {
            path: path.to_owned(),
            line: 0,
        })?;
        let malformed = || CacheError::Malformed {
            path: path.to_owned(),
            line: number.saturating_add(1),
        };
        match key {
            "" if line == LEAN_HEAD => Ok(line.to_owned()),
            "" if LEAN_HEAD
                .rsplit_once(' ')
                .is_some_and(|(layout, _)| line.starts_with(layout)) =>
            {
                Err(CacheError::OlderFormat(path.to_owned()))
            }
            "" => Err(malformed()),
            key => line
                .strip_prefix(key)
                .and_then(|rest| rest.strip_prefix(' '))
                .map(str::to_owned)
                .ok_or_else(malformed),
        }
    };
    let malformed = |line: usize| CacheError::Malformed {
        path: path.to_owned(),
        line,
    };
    let sha = |text: &str, line: usize| match text {
        "-" => Ok(None),
        text => Sha256::try_from(text)
            .map(Some)
            .map_err(|_| malformed(line)),
    };
    next("")?;
    let row = next("row")?;
    let seed_record = sha(&next("seed_record")?, 3)?;
    let seed_words = sha(&next("seed_words")?, 4)?;
    let pads = sha(&next("pads")?, 5)?.ok_or_else(|| malformed(5))?;
    let frames = FrameCount(next("frames")?.parse().map_err(|_| malformed(6))?);
    let recorder = Recorder {
        lsnes: sha(&next("lsnes")?, 7)?.ok_or_else(|| malformed(7))?,
        server: sha(&next("server")?, 8)?.ok_or_else(|| malformed(8))?,
    };
    let entries = text
        .lines()
        .enumerate()
        .skip(8)
        .filter(|(_, line)| !line.starts_with('#'))
        .map(|(number, line)| {
            let bad = || malformed(number.saturating_add(1));
            let mut fields = line.split(' ');
            let mut field = || fields.next().ok_or_else(bad);
            let frame = Frame(field()?.parse().map_err(|_| bad())?);
            let offset = field()?.parse().map_err(|_| bad())?;
            let length = field()?.parse().map_err(|_| bad())?;
            let cut = CutKind::from_letter(field()?).ok_or_else(bad)?;
            Ok(Entry {
                frame,
                offset,
                length,
                cut,
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Index {
        row,
        seed_record,
        seed_words,
        pads,
        frames,
        recorder,
        entries,
    })
}

fn read(path: PathBuf) -> Result<Vec<u8>, CacheError> {
    std::fs::read(&path).map_err(|error| CacheError::Io { path, error })
}

impl Cache {
    pub fn open(root: &Path, row: &Row) -> Result<Self, CacheError> {
        let directory = root.join(&row.id.0);
        let (index_name, records_name) = FILES;
        let index_path = directory.join(index_name);
        let text = read(index_path.clone())?;
        let text = String::from_utf8_lossy(&text);
        let index = parse_index(&index_path, &text)?;
        if index.row != row.id.0 {
            return Err(CacheError::WrongRow(index.row));
        }
        let pins = [
            (index.seed_record == row.seed_record, Pin::SeedRecord),
            (index.seed_words == row.seed_words, Pin::SeedWords),
            (index.pads == row.pads, Pin::Pads),
            (index.frames == row.frames, Pin::Frames),
            (
                u64::try_from(index.entries.len()).ok() == Some(row.frames.0),
                Pin::Frames,
            ),
        ];
        if let Some((_, pin)) = pins.iter().find(|(same, _)| !same) {
            return Err(CacheError::Stale(*pin));
        }
        let records_path = directory.join(records_name);
        let io = |error| CacheError::Io {
            path: records_path.clone(),
            error,
        };
        let records = File::open(&records_path).map_err(io)?;
        let bytes = records.metadata().map_err(io)?.len();
        let bytes = usize::try_from(bytes).map_err(|_| CacheError::Io {
            path: records_path.clone(),
            error: std::io::ErrorKind::FileTooLarge.into(),
        })?;
        let hits_path = directory.join("hits.txt");
        let (watched, hits) = match std::fs::read(&hits_path) {
            Ok(text) => parse_hits(&hits_path, &String::from_utf8_lossy(&text))?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                (Vec::new(), BTreeMap::new())
            }
            Err(error) => {
                return Err(CacheError::Io {
                    path: hits_path,
                    error,
                });
            }
        };
        Ok(Self {
            recorder: index.recorder,
            entries: index.entries,
            records: Mutex::new(Records {
                file: records,
                memories: lean::Memories::default(),
                at: None,
            }),
            records_path,
            bytes,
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
        self.bytes
    }

    pub fn record(&self, entry: &Entry) -> Result<FrameRecord, CacheError> {
        let position = self
            .entries
            .binary_search_by_key(&entry.frame, |entry| entry.frame)
            .map_err(|_| CacheError::OutOfRange(entry.frame))?;
        self.read(position, &mut Vec::new())
    }

    pub fn records(&self) -> impl Iterator<Item = Result<(Frame, FrameRecord), CacheError>> + '_ {
        let mut bytes = Vec::new();
        self.entries
            .iter()
            .enumerate()
            .map(move |(position, entry)| {
                let record = self.read(position, &mut bytes)?;
                Ok((entry.frame, record))
            })
    }

    fn read(&self, position: usize, bytes: &mut Vec<u8>) -> Result<FrameRecord, CacheError> {
        let entry = self
            .entries
            .get(position)
            .ok_or(CacheError::OutOfRange(Frame(u64::MAX)))?;
        let mut records = self.records.lock().unwrap_or_else(PoisonError::into_inner);
        let Records { file, memories, at } = &mut *records;
        let follows = at.and_then(|at| at.checked_add(1)) == Some(position);
        let first = if follows {
            position
        } else {
            position.saturating_sub(position % lean::KEY_INTERVAL)
        };
        *at = None;
        let mut last = None;
        for (link, entry) in self
            .entries
            .iter()
            .enumerate()
            .take(position.saturating_add(1))
            .skip(first)
        {
            self.read_bytes(file, entry, bytes)?;
            let record = lean::decode(bytes, memories).map_err(|error| CacheError::Record {
                frame: entry.frame,
                error,
            })?;
            *at = Some(link);
            last = Some(record);
        }
        let record = last.ok_or(CacheError::OutOfRange(entry.frame))?;
        drop(records);
        self.checked(entry, record)
    }

    fn read_bytes(
        &self,
        file: &mut File,
        entry: &Entry,
        bytes: &mut Vec<u8>,
    ) -> Result<(), CacheError> {
        let within = entry
            .offset
            .checked_add(entry.length)
            .is_some_and(|end| end <= self.bytes);
        let start = u64::try_from(entry.offset)
            .ok()
            .filter(|_| within)
            .ok_or(CacheError::OutOfRange(entry.frame))?;
        bytes.resize(entry.length, 0);
        file.seek(SeekFrom::Start(start))
            .and_then(|_| file.read_exact(bytes))
            .map_err(|error| CacheError::Io {
                path: self.records_path.clone(),
                error,
            })
    }

    fn checked(&self, entry: &Entry, record: FrameRecord) -> Result<FrameRecord, CacheError> {
        if record.index != entry.frame.0 || CutKind::of(record.cut) != entry.cut {
            return Err(CacheError::Mismatch(entry.frame));
        }
        let mut record = record;
        if let Some(hits) = self.hits.get(&entry.frame.0) {
            record.hits.clone_from(hits);
        }
        Ok(record)
    }
}

#[cfg(test)]
mod tests;
