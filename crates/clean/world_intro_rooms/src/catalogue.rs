//! The catalogue: one behaviour for each entry of the spec.

use enum_map::Enum;
use types::{Checked, Kind, Switch};

/// A spec entry, by its id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum)]
pub enum BehaviourId {
    /// Each flashback opens its own room.
    ShowIntroRoom,
    /// Samus appears at her own spot in each flashback.
    PlaceSamusInIntroRoom,
}

/// A spec entry as the model carries it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Behaviour {
    /// Its id.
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

/// Spec: `ShowIntroRoom`.
const SHOW_INTRO_ROOM: Behaviour = Behaviour {
    id: BehaviourId::ShowIntroRoom,
    summary: "each flashback opens its own room for the demo to play in",
    kind: Kind::Mechanic,
    switch: Switch::Fixed,
    checked: Checked::ByVectors,
};

/// Spec: `PlaceSamusInIntroRoom`.
const PLACE_SAMUS_IN_INTRO_ROOM: Behaviour = Behaviour {
    id: BehaviourId::PlaceSamusInIntroRoom,
    summary: "Samus appears at her own spot in each flashback, with the item that scene shows",
    kind: Kind::Mechanic,
    switch: Switch::Fixed,
    checked: Checked::ByVectors,
};

/// The catalogue entry of a spec entry.
#[must_use]
pub const fn behaviour(id: BehaviourId) -> Behaviour {
    match id {
        BehaviourId::ShowIntroRoom => SHOW_INTRO_ROOM,
        BehaviourId::PlaceSamusInIntroRoom => PLACE_SAMUS_IN_INTRO_ROOM,
    }
}
