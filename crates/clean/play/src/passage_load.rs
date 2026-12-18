use rooms::doors::{PendingRoomLoad, RoomLoadCompletion, RoomLoadCompletionRefusal};
use types::DoorwayId;

pub trait PassageLoader {
    type Output;
    type Refusal;

    fn load(self, doorway: DoorwayId) -> Result<LoadedPassageRoom<Self::Output>, Self::Refusal>;
}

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

pub type PassageLoadOutcome<L> =
    Result<Option<<L as PassageLoader>::Output>, PassageLoadRefusal<<L as PassageLoader>::Refusal>>;

pub fn passage_load_handoff<L: PassageLoader>(
    pending: Option<PendingRoomLoad<'_>>,
    loader: L,
) -> PassageLoadOutcome<L> {
    let Some(pending) = pending else {
        return Ok(None);
    };
    let room = loader
        .load(pending.doorway())
        .map_err(PassageLoadRefusal::Loader)?;
    pending
        .loaded(room.completion)
        .map_err(PassageLoadRefusal::Rooms)?;
    Ok(Some(room.output))
}
