use rooms::doors::Doors;
use serde::Deserialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(from = "bool")]
pub enum RoomPreparation {
    Ready,
    Preparing,
}

impl From<bool> for RoomPreparation {
    fn from(preparing: bool) -> Self {
        if preparing {
            Self::Preparing
        } else {
            Self::Ready
        }
    }
}

pub trait RoomWork {
    type Outcome;
    type Refusal;

    fn preparation(self) -> Result<Self::Outcome, Self::Refusal>;

    fn passage(self) -> Result<Self::Outcome, Self::Refusal>;

    fn play(self) -> Result<Self::Outcome, Self::Refusal>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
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

    pub fn run<W: RoomWork>(self, work: W) -> Result<W::Outcome, W::Refusal> {
        match self {
            Self::Preparation => work.preparation(),
            Self::Passage => work.passage(),
            Self::Play => work.play(),
        }
    }
}
