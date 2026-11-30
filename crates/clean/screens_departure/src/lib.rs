#![cfg(not(doctest))]

mod cut;
mod outcome;
mod take;

pub use cut::{
    Cut, CutEnd, InheritedRun, LoadAsk, LoaderWork, SceneReport, StationHandsOn, StationStage,
};
pub use outcome::{CutTaken, FlightStart, LoadOpening, RandomDraw};
pub use take::take_cut;
pub use types::departure::{
    CarriedDestination, DepartureScene, DepartureState, EntryDoor, FlightDestination, LoadStage,
    NextCut, StationCuts,
};
