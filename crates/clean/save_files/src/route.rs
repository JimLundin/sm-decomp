use crate::state::{Destination, RunSnapshot};
use serde::{Deserialize, Serialize};
use types::options::{FileBegins, Settings};

#[must_use]
pub const fn file_begins(destination: Destination) -> Option<FileBegins> {
    match destination {
        Destination::Intro => Some(FileBegins::Intro),
        Destination::ZebesFlight => Some(FileBegins::Escape),
        Destination::CeresArrival => Some(FileBegins::CeresArrival),
        Destination::InPlay => Some(FileBegins::InPlay),
        Destination::Unrecognized(_) => None,
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedStart {
    pub run: Box<RunSnapshot>,
    pub settings: Settings,
}
