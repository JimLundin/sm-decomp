//! The departure from Ceres to the Landing Site load, and the State it carries between cuts.
//!
//! The State says which scene takes the cuts, the room she left's entry door and the
//! destination the load opens with; the game saves and restores it whole.

use serde::{Deserialize, Serialize};

use crate::DoorwayId;

/// Where the gunship is headed as the station hands off.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FlightDestination {
    /// On to Zebes and its Landing Site: the flight starts.
    LandingSite,
    /// Back to Ceres: no flight starts (Spec: `SceneTakesTheCut`).
    BackToCeres,
}

/// The destination the departure keeps from the flight's start until the load opens: only the
/// Landing Site can be carried.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CarriedDestination {
    /// Crateria's Landing Site.
    LandingSite,
}

/// The door she entered the room she left through, or none (Spec: `EntryDoorForgotten`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EntryDoor {
    /// She entered through this doorway.
    Entered(DoorwayId),
    /// The room keeps no entry door.
    NoDoor,
}

/// Whether the station has yet to take a cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StationCuts {
    /// The station's first cut is still to come.
    FirstToCome,
    /// The station has taken a cut.
    Underway,
}

/// Whether the Landing Site load has opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LoadStage {
    /// The load waits for loader work to open it.
    Waiting,
    /// The load has opened: loader work continues it.
    Opened,
}

/// Which of the departure's three parts takes the cuts (Spec: `SceneTakesTheCut`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DepartureScene {
    /// The station explosion, until it hands off.
    Station(StationCuts),
    /// The flight to Zebes, with the destination it carries.
    Flight(CarriedDestination),
    /// The Landing Site load, with the destination it opens with and whether it has opened.
    Loading {
        /// Where the load takes her.
        destination: CarriedDestination,
        /// Whether it has opened.
        load: LoadStage,
    },
}

/// Whether the next cut begins new work, or carries on the work of a frame begun before.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum NextCut {
    /// The next cut begins new work.
    BeginsNewWork,
    /// The next cut carries on work already begun.
    ContinuesWork,
}

/// Everything the departure remembers from one cut to the next. A caller may build it at any
/// value its types allow, read each part back, carry it, save it and restore it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DepartureState {
    /// Which part takes the cuts, with what that part keeps.
    pub scene: DepartureScene,
    /// Whether the next cut begins new work.
    pub next_cut: NextCut,
    /// The entry door of the room she left.
    pub entry_door: EntryDoor,
}

impl DepartureState {
    /// Spec: `SceneTakesTheCut`. The State as the blackout dispatches the station explosion:
    /// the station takes this same cut as its first, the cut begins new work, and the room she
    /// left keeps the entry door it had.
    #[must_use]
    pub const fn dispatched(entry_door: EntryDoor) -> Self {
        Self {
            scene: DepartureScene::Station(StationCuts::FirstToCome),
            next_cut: NextCut::BeginsNewWork,
            entry_door,
        }
    }
}
