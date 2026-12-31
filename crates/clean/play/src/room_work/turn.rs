use rooms::doors::Doors;
use session::modes::WorkStart;

pub use types::RoomPreparation;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomTurn {
    Preparation,
    Passage,
    Play,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WeaponWork {
    Absent,
    Preparation(RoomPreparation),
    Play(WorkStart),
    LivePassage,
}

impl RoomTurn {
    #[must_use]
    pub const fn weapon_work(self, work: WorkStart) -> WeaponWork {
        match self {
            Self::Preparation => WeaponWork::Preparation(RoomPreparation::Preparing),
            Self::Passage => WeaponWork::Absent,
            Self::Play => WeaponWork::Play(work),
        }
    }

    #[must_use]
    pub const fn of(preparation: RoomPreparation, doors: &Doors) -> Self {
        match (preparation, doors) {
            (RoomPreparation::Preparing, _) => Self::Preparation,
            (RoomPreparation::Ready, Doors::Passing(_)) => Self::Passage,
            (RoomPreparation::Ready, Doors::Play) => Self::Play,
        }
    }
}
