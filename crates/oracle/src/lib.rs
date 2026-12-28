pub mod cache;
pub mod cli;
pub mod corpus;
pub use oracle_record::game;
pub use oracle_record::inputs;
pub mod ladder;
pub use oracle_record::lock;
pub use oracle_record::lsnes::Streams;
pub mod lsnes;
pub mod measure;
pub use oracle_record as record;
pub mod seed;

pub use record::{
    ApuAccess, ApuAccessKind, Beam, CpuMode, CpuRegisters, Cut, FrameRecord, Hit, Nmi, NmiKind,
    Pad, PadPoll, PpuRegisters, ScanHeight,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OracleId {
    pub emulator: &'static str,
    pub version: &'static str,
    pub patches: &'static [&'static str],
    pub fixes: &'static [&'static str],
}

#[derive(Clone, Debug)]
pub enum Start {
    PowerOn,
    InitialMovie(Vec<u8>),
    State(Vec<u8>),
}

#[derive(Debug)]
pub enum OracleError {
    Rom,
    State,
    Watch,
    Lsnes(lsnes::Failure),
}

impl core::fmt::Display for OracleError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Rom => write!(f, "the emulator rejected the ROM"),
            Self::State => write!(f, "the emulator rejected the saved state"),
            Self::Watch => write!(f, "a watched address exceeds 24 bits"),
            Self::Lsnes(failure) => write!(f, "{failure}"),
        }
    }
}

impl std::error::Error for OracleError {}

#[cfg(test)]
fn with_byte(bytes: &[u8], at: usize, value: u8) -> Option<Vec<u8>> {
    let (head, tail) = bytes.split_at_checked(at)?;
    let (_, rest) = tail.split_first()?;
    Some([head, core::slice::from_ref(&value), rest].concat())
}
