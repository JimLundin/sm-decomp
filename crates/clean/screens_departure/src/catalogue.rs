//! The catalogue: one behaviour per entry of the departure's spec.

use enum_map::Enum;
use types::{Checked, Kind, Switch};

/// A behaviour of the spec, by its entry id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum)]
pub enum BehaviourId {
    /// Which part takes each cut, what the flight starts with and when the load opens.
    SceneTakesTheCut,
    /// On which cuts the cinematics draw a random number.
    CinematicRandomDraws,
    /// When the room she left forgets its entry door.
    EntryDoorForgotten,
}

/// One catalogue entry: what the player sees, its kind, how it can be adjusted and how the spec
/// checks it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Behaviour {
    /// Its spec entry.
    pub id: BehaviourId,
    /// What the player sees.
    pub summary: &'static str,
    /// What kind of behaviour it is.
    pub kind: Kind,
    /// How it can be adjusted.
    pub switch: Switch,
    /// How the spec checks it.
    pub checked: Checked,
}

/// The catalogue entry of a behaviour.
#[must_use]
pub const fn behaviour(id: BehaviourId) -> Behaviour {
    match id {
        BehaviourId::SceneTakesTheCut => Behaviour {
            id: BehaviourId::SceneTakesTheCut,
            summary: "The station takes the cuts until it hands off, then the flight, then the \
                      Landing Site load.",
            kind: Kind::Timing,
            switch: Switch::Fixed,
            checked: Checked::ByVectors,
        },
        BehaviourId::CinematicRandomDraws => Behaviour {
            id: BehaviourId::CinematicRandomDraws,
            summary: "The cinematics draw one random number per frame of their own, on the cuts \
                      that frame lands on.",
            kind: Kind::Timing,
            switch: Switch::Fixed,
            checked: Checked::ByVectors,
        },
        BehaviourId::EntryDoorForgotten => Behaviour {
            id: BehaviourId::EntryDoorForgotten,
            summary: "Once the station's setup begins, the room she left keeps no entry door, so \
                      the Landing Site load starts her without one.",
            kind: Kind::Mechanic,
            switch: Switch::Fixed,
            checked: Checked::ByVectors,
        },
    }
}
