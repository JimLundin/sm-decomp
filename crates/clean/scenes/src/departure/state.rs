use rooms::NamedStart;
use serde::{Deserialize, Serialize};
use types::DoorwayId;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EntryDoor {
    Entered(DoorwayId),
    NoDoor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StationCuts {
    FirstToCome,
    Underway,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LoadStage {
    Waiting,
    Opened,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DepartureScene {
    Station(StationCuts),
    Flight(NamedStart),
    Loading {
        destination: NamedStart,
        load: LoadStage,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum NextCut {
    BeginsNewWork,
    ContinuesWork,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DepartureState {
    pub scene: DepartureScene,
    pub next_cut: NextCut,
    pub entry_door: EntryDoor,
}

impl DepartureState {
    #[must_use]
    pub const fn dispatched(entry_door: EntryDoor) -> Self {
        Self {
            scene: DepartureScene::Station(StationCuts::FirstToCome),
            next_cut: NextCut::BeginsNewWork,
            entry_door,
        }
    }
}
