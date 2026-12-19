pub mod cache;
pub mod cli;
pub mod corpus;
pub use oracle_record::game;
pub use oracle_record::inputs;
pub mod ladder;
pub use oracle_record::lock;
pub mod lsnes;
pub mod measure;
pub use oracle_record as record;
pub mod seed;

pub use record::{
    ApuAccess, ApuAccessKind, Beam, CpuRegisters, Cut, FrameRecord, Hit, Nmi, NmiKind, Pad,
    PpuRegisters,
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
    State(Vec<u8>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Streams {
    Ppu,
    PpuAndApuLog,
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
