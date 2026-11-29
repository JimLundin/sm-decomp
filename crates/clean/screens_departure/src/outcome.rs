//! Who took a cut, and what the caller acts on: a random draw, the flight's start or the
//! load's opening.

use types::departure::{CarriedDestination, EntryDoor};

use crate::cut::InheritedRun;

/// Whether a cut draws a random number from the random sequence (Spec: `CinematicRandomDraws`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RandomDraw {
    /// The sequence advances once on this cut.
    Drawn,
    /// The sequence doesn't advance on this cut.
    Skipped,
}

/// What the flight starts with: the run the station handed on, and the destination it carries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlightStart<Health, Sprites> {
    /// The run, as the station handed it on.
    pub run: InheritedRun<Health, Sprites>,
    /// Where the flight takes her.
    pub destination: CarriedDestination,
}

/// What the Landing Site load opens with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoadOpening {
    /// Where the load takes her.
    pub destination: CarriedDestination,
    /// The entry door of the room she left.
    pub entry_door: EntryDoor,
}

/// Who took a cut (Spec: `SceneTakesTheCut`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CutTaken<Health, Sprites> {
    /// The station took it, drawing or not.
    Station(RandomDraw),
    /// The flight started and took it as its first, drawing or not.
    FlightStarts(FlightStart<Health, Sprites>, RandomDraw),
    /// The running flight took it, drawing or not.
    Flight(RandomDraw),
    /// The loader opened the load.
    LoaderOpens(LoadOpening),
    /// The loader continued the open load.
    LoaderContinues,
    /// No part took it: nothing changed and nothing is drawn.
    Refused,
}
