use types::options::{Settings, WayOut};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileStart {
    Starts(Settings),
    NoWay,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NextPiece(pub WayOut);
