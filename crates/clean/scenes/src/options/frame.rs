use crate::options::stage::WayOut;
use types::options::Settings;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum FileStart {
    Starts(Settings),
    NoWay,
}

impl FileStart {
    #[must_use]
    pub const fn of(file: Option<Settings>) -> Self {
        match file {
            Some(settings) => Self::Starts(settings),
            None => Self::NoWay,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NextPiece(pub WayOut);
