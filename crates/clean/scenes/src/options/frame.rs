use crate::options::stage::WayOut;
use types::options::Settings;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileStart {
    Starts(Settings),
    NoWay,
}

impl From<Option<Settings>> for FileStart {
    fn from(file: Option<Settings>) -> Self {
        match file {
            Some(settings) => Self::Starts(settings),
            None => Self::NoWay,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NextPiece(pub WayOut);
