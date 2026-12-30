use rooms::doors::Doors;

pub use types::RoomPreparation;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomTurn {
    Preparation,
    Passage,
    Play,
}

impl RoomTurn {
    #[must_use]
    pub const fn of(preparation: RoomPreparation, doors: &Doors) -> Self {
        match (preparation, doors) {
            (RoomPreparation::Preparing, _) => Self::Preparation,
            (RoomPreparation::Ready, Doors::Passing(_)) => Self::Passage,
            (RoomPreparation::Ready, Doors::Play) => Self::Play,
        }
    }
}
