#![cfg(not(doctest))]

mod cut;
mod outcome;
mod state;
mod take;

pub use cut::{
    Cut, CutEnd, InheritedRun, LoadAsk, LoaderWork, SceneReport, StationHandsOn, StationStage,
};
pub use outcome::{CutTaken, FlightStart, LoadOpening, RandomDraw};
pub use state::{
    CarriedDestination, DepartureScene, DepartureState, EntryDoor, FlightDestination, LoadStage,
    NextCut, StationCuts,
};
pub use take::take_cut;
