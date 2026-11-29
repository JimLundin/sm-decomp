#![cfg(not(doctest))]
//! The departure: from the blackout's dispatch of the station explosion to the Landing Site
//! load. It decides which of its three parts takes each cut (the station, the flight to Zebes or
//! the load), on which cuts the cinematics draw a random number, what the flight starts with,
//! when the load opens, and when the room she left forgets its entry door.
//!
//! The caller hands each cut to [`take_cut`] with the [`DepartureState`] it carries, and acts on
//! the [`CutTaken`] it gets back: it runs the part named, advances the random sequence when told
//! to, and starts the flight or opens the load with the values given.

mod catalogue;
mod cut;
mod outcome;
mod take;

pub use catalogue::{Behaviour, BehaviourId, behaviour};
pub use cut::{
    Cut, CutEnd, InheritedRun, LoadAsk, LoaderWork, SceneReport, StationHandsOn, StationStage,
};
pub use outcome::{CutTaken, FlightStart, LoadOpening, RandomDraw};
pub use take::take_cut;
pub use types::departure::{
    CarriedDestination, DepartureScene, DepartureState, EntryDoor, FlightDestination, LoadStage,
    NextCut, StationCuts,
};
