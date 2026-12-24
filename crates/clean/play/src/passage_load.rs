use rooms::doors::{PendingRoomLoad, RoomLoadCompletion, RoomLoadCompletionRefusal};
use types::DoorwayId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoadedPassageRoom<O> {
    pub output: O,
    pub completion: Option<RoomLoadCompletion>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PassageLoadRefusal<R> {
    Loader(R),
    Rooms(RoomLoadCompletionRefusal),
}

impl<R> PassageLoadRefusal<R> {
    pub fn fold<T>(
        self,
        loader: impl FnOnce(R) -> T,
        rooms: impl FnOnce(RoomLoadCompletionRefusal) -> T,
    ) -> T {
        match self {
            Self::Loader(refusal) => loader(refusal),
            Self::Rooms(refusal) => rooms(refusal),
        }
    }
}

pub fn passage_load_handoff<O, R>(
    pending: Option<PendingRoomLoad<'_>>,
    load: impl FnOnce(DoorwayId) -> Result<LoadedPassageRoom<O>, R>,
) -> Result<Option<O>, PassageLoadRefusal<R>> {
    let Some(waiting) = pending else {
        return Ok(None);
    };
    match load(waiting.doorway()) {
        Ok(room) => {
            waiting
                .loaded(room.completion)
                .map_err(PassageLoadRefusal::Rooms)?;
            Ok(Some(room.output))
        }
        Err(refusal) => {
            waiting.failed();
            Err(PassageLoadRefusal::Loader(refusal))
        }
    }
}
