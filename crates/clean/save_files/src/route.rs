use types::options::FileBegins;
use types::save_files::Destination;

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
