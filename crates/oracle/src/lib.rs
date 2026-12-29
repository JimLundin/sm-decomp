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

#[derive(Clone, Debug)]
pub enum Start {
    PowerOn,
    InitialMovie(Vec<u8>),
    State(Vec<u8>),
}

#[derive(Debug, thiserror::Error)]
pub enum OracleError {
    #[error("the emulator rejected the ROM")]
    Rom,
    #[error("the emulator rejected the saved state")]
    State,
    #[error("a watched address exceeds 24 bits")]
    Watch,
    #[error("{0}")]
    Lsnes(lsnes::EmulatorError),
}

#[cfg(test)]
fn with_byte(bytes: &[u8], at: usize, value: u8) -> Option<Vec<u8>> {
    let (head, tail) = bytes.split_at_checked(at)?;
    let (_, rest) = tail.split_first()?;
    Some([head, core::slice::from_ref(&value), rest].concat())
}
