use core::fmt;
use std::collections::HashSet;

use serde::Deserialize;
use sha2::Digest;
use toml::Spanned;

pub const FORMAT: u64 = 2;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RowId(pub String);

impl RowId {
    #[must_use]
    pub const fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

impl fmt::Display for RowId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Frame(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FrameCount(pub u64);

impl FrameCount {
    #[must_use]
    pub const fn count(self) -> u64 {
        self.0
    }

    #[must_use]
    pub fn has_frames(self, frames: usize) -> bool {
        u64::try_from(frames) == Ok(self.count())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Sha256(pub [u8; 32]);

const fn hex_digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte.wrapping_sub(b'0')),
        b'a'..=b'f' => Some(byte.wrapping_sub(b'a').wrapping_add(10)),
        _ => None,
    }
}

impl Sha256 {
    #[must_use]
    pub fn of(bytes: &[u8]) -> Self {
        Self(sha2::Sha256::digest(bytes).into())
    }
}

impl TryFrom<&str> for Sha256 {
    type Error = ErrorKind;

    fn try_from(text: &str) -> Result<Self, Self::Error> {
        text.parse()
    }
}

impl core::str::FromStr for Sha256 {
    type Err = ErrorKind;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let digits: Vec<u8> = text
            .bytes()
            .map(hex_digit)
            .collect::<Option<Vec<u8>>>()
            .ok_or(ErrorKind::BadSha256)?;
        let (chunks, []) = digits.as_chunks::<2>() else {
            return Err(ErrorKind::BadSha256);
        };
        let pairs: &[[u8; 2]; 32] = chunks.try_into().map_err(|_| ErrorKind::BadSha256)?;
        Ok(Self(pairs.map(|[high, low]| high.wrapping_shl(4) | low)))
    }
}

impl fmt::Display for Sha256 {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for byte in self.0 {
            write!(formatter, "{byte:02x}")?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Start {
    PowerOn,
    Seed { capture: String, index: u32 },
}

impl fmt::Display for Start {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PowerOn => formatter.write_str("power-on"),
            Self::Seed { capture, index } => write!(formatter, "{capture}:{index}"),
        }
    }
}

impl TryFrom<&str> for Start {
    type Error = ErrorKind;

    fn try_from(text: &str) -> Result<Self, Self::Error> {
        text.parse()
    }
}

impl core::str::FromStr for Start {
    type Err = ErrorKind;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        if text == "power-on" {
            Ok(Self::PowerOn)
        } else {
            Self::seed(text)
        }
    }
}

impl Start {
    fn seed(text: &str) -> Result<Self, ErrorKind> {
        let (capture, index) = text.split_once(':').ok_or(ErrorKind::BadStart)?;
        if !capture.is_empty() && index.bytes().all(|byte| byte.is_ascii_digit()) {
            Ok(Self::Seed {
                capture: capture.to_owned(),
                index: index.parse().map_err(|_| ErrorKind::BadStart)?,
            })
        } else {
            Err(ErrorKind::BadStart)
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Oracle {
    pub emulator: String,
    pub version: String,
    pub server: Sha256,
    pub fixes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bundle {
    pub name: String,
    pub sha256: Sha256,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Header {
    pub oracle: Oracle,
    pub bundles: Vec<Bundle>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub id: RowId,
    pub start: Start,
    pub seed_record: Option<Sha256>,
    pub seed_words: Option<Sha256>,
    pub pads: Sha256,
    pub frames: FrameCount,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lock {
    pub header: Header,
    pub rows: Vec<Row>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ErrorKind {
    InvalidToml,
    Format(u64),
    BadSha256,
    BadStart,
    DuplicateRow(RowId),
}

impl fmt::Display for ErrorKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidToml => formatter.write_str("invalid TOML or lock fields"),
            Self::Format(format) => write!(formatter, "format {format}, expected {FORMAT}"),
            Self::BadSha256 => formatter.write_str("invalid SHA-256"),
            Self::BadStart => formatter.write_str("invalid start"),
            Self::DuplicateRow(id) => write!(formatter, "row `{id}` entered twice"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LockError {
    pub line: usize,
    pub kind: ErrorKind,
}

impl fmt::Display for LockError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "lock line {}: {}", self.line, self.kind)
    }
}

impl std::error::Error for LockError {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    format: Spanned<u64>,
    oracle: Spanned<OracleFields>,
    #[serde(default)]
    bundles: Vec<Spanned<BundleFields>>,
    #[serde(default, rename = "row")]
    rows: Vec<Spanned<RowFields>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OracleFields {
    emulator: String,
    version: String,
    server: String,
    fixes: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BundleFields {
    name: String,
    sha256: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RowFields {
    id: String,
    start: String,
    seed_record: Option<String>,
    seed_words: Option<String>,
    pads: String,
    frames: u64,
}

impl OracleFields {
    fn decode(self) -> Result<Oracle, ErrorKind> {
        Ok(Oracle {
            emulator: self.emulator,
            version: self.version,
            server: Sha256::try_from(self.server.as_str())?,
            fixes: self.fixes,
        })
    }
}

impl BundleFields {
    fn decode(self) -> Result<Bundle, ErrorKind> {
        Ok(Bundle {
            name: self.name,
            sha256: Sha256::try_from(self.sha256.as_str())?,
        })
    }
}

impl TryFrom<RowFields> for Row {
    type Error = ErrorKind;

    fn try_from(fields: RowFields) -> Result<Self, Self::Error> {
        let pin = |value: &str| Sha256::try_from(value);
        Ok(Self {
            id: RowId(fields.id),
            start: Start::try_from(fields.start.as_str())?,
            seed_record: fields.seed_record.as_deref().map(pin).transpose()?,
            seed_words: fields.seed_words.as_deref().map(pin).transpose()?,
            pads: pin(&fields.pads)?,
            frames: FrameCount(fields.frames),
        })
    }
}

fn invalid_toml(text: &str, error: &toml::de::Error) -> LockError {
    let offset = error.span().map(|span| span.start).unwrap_or_default();
    lock_error(text, offset, ErrorKind::InvalidToml)
}

fn lock_error(text: &str, offset: usize, kind: ErrorKind) -> LockError {
    let prefix = text.as_bytes().get(..offset).unwrap_or_default();
    let line = prefix.split(|&byte| byte == b'\n').count();
    LockError { line, kind }
}

fn converted<T, U>(
    text: &str,
    value: Spanned<T>,
    decode: impl FnOnce(T) -> Result<U, ErrorKind>,
) -> Result<U, LockError> {
    let offset = value.span().start;
    decode(value.into_inner()).map_err(|kind| lock_error(text, offset, kind))
}

fn header(
    text: &str,
    oracle: Spanned<OracleFields>,
    bundles: Vec<Spanned<BundleFields>>,
) -> Result<Header, LockError> {
    let identity = converted(text, oracle, OracleFields::decode)?;
    let assets = bundles
        .into_iter()
        .map(|bundle| converted(text, bundle, BundleFields::decode))
        .collect::<Result<Vec<Bundle>, LockError>>()?;
    Ok(Header {
        oracle: identity,
        bundles: assets,
    })
}

fn rows(text: &str, fields: Vec<Spanned<RowFields>>) -> Result<Vec<Row>, LockError> {
    let unique = UniqueRows {
        ids: HashSet::with_capacity(fields.len()),
        rows: Vec::with_capacity(fields.len()),
    };
    fields
        .into_iter()
        .try_fold(unique, |kept, entry| kept.with(text, entry))
        .map(|kept| kept.rows)
}

struct UniqueRows {
    ids: HashSet<RowId>,
    rows: Vec<Row>,
}

impl UniqueRows {
    fn with(mut self, text: &str, entry: Spanned<RowFields>) -> Result<Self, LockError> {
        let offset = entry.span().start;
        let row = converted(text, entry, Row::try_from)?;
        if self.ids.insert(row.id.clone()) {
            self.rows.push(row);
            Ok(self)
        } else {
            Err(lock_error(text, offset, ErrorKind::DuplicateRow(row.id)))
        }
    }
}

impl Lock {
    pub fn read(path: &std::path::Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        Self::parse(&text).map_err(|error| format!("{}: {error}", path.display()))
    }

    pub fn parse(text: &str) -> Result<Self, LockError> {
        let document: Document =
            toml::from_str(text).map_err(|error| invalid_toml(text, &error))?;
        let &format = document.format.get_ref();
        match format {
            FORMAT => Ok(Self {
                header: header(text, document.oracle, document.bundles)?,
                rows: rows(text, document.rows)?,
            }),
            other => Err(lock_error(
                text,
                document.format.span().start,
                ErrorKind::Format(other),
            )),
        }
    }

    #[must_use]
    pub fn row(&self, id: &RowId) -> Option<&Row> {
        self.rows.iter().find(|row| &row.id == id)
    }
}
