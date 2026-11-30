use serde::{Deserialize, Serialize};
use types::ceres_blackout::FinishedPasses;
use types::save_files::ExploredCells;
use types::supplies::Supplies;
use types::{Facing, Pair, Px, WholeEnergy};

use crate::state::StatusBarFrames;

/// The current whole energy observed from the run's Health owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Health {
    pub energy: WholeEnergy,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mover {
    Player,
    StationElevator,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CountdownRuns {
    Counts,
    OnlyShows,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatusBarStock(pub u16);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomName(pub String);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrdinaryHudInputs {
    pub stock: StatusBarStock,
    pub facing: Facing,
    pub position: Pair<Px>,
    pub room: RoomName,
    pub map: ExploredCells,
    pub mini_map_runs: bool,
    pub mini_map_off: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HudEvent {
    ItemSelectPressed,
    ItemCancelPressed,
    Collected,
    SelectionDropped,
    NoClickReason,
    MiniMapTurnedOn,
    NewArea,
    BossEncountered,
    MotherBrainFalling,
    CountdownStarts,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LockedStatusBar {
    pub mover: Mover,
    pub energy: WholeEnergy,
    pub frame: StatusBarFrames,
    pub finished: FinishedPasses,
    pub countdown: CountdownRuns,
    pub ordinary: OrdinaryHudInputs,
    pub supplies: Supplies,
    pub events: Vec<HudEvent>,
}
