use serde::{Deserialize, Serialize};

use crate::DoorwayId;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FinishedPasses(pub u16);

impl FinishedPasses {
    #[must_use]
    pub const fn counted_up(self) -> Self {
        Self(self.0.wrapping_add(1))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FlightDestination {
    LandingSite,
    BackToCeres,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CarriedDestination {
    LandingSite,
}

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
    Flight(CarriedDestination),
    Loading {
        destination: CarriedDestination,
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
