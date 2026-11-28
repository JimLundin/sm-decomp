//! Spec: `StartRoute`. How a chosen file begins, from the restart point it was saved with.

use types::options::FileBegins;
use types::save_files::Destination;

/// Spec: `StartRoute`. How a file saved with this destination begins after the options menu.
///
/// The intro; the escape from the space station, for a file saved at the flight to Zebes; the
/// arrival at Ceres; or play at once, for a file saved in normal play. An unrecognized
/// destination begins no way this owner names, and what the options menu does then is its own.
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
