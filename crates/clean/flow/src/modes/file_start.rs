use crate::modes::scene::ModeEnd;
use types::options::FileBegins;

#[must_use]
pub const fn file_start_end(begins: FileBegins) -> ModeEnd {
    match begins {
        FileBegins::Intro => ModeEnd::NewFileReady,
        FileBegins::Escape => ModeEnd::SavedEscapeReady,
        FileBegins::CeresArrival => ModeEnd::SavedArrivalReady,
        FileBegins::InPlay => ModeEnd::SavedRoomReady,
    }
}
