//! The behaviours this model carries out, one per spec entry.

use types::{Checked, Kind, Switch};

/// A spec entry's id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BehaviourId {
    /// The way into the shaft prepares the flat view before it tilts.
    ShaftViewStarts,
    /// Leaving the shaft turns the screen back to its tiled view.
    ShaftViewEnds,
    /// The shaft's escape setup makes the four door cells solid.
    ShaftDoorSeals,
}

impl BehaviourId {
    /// Every entry, in the spec's order.
    pub const ALL: [Self; 3] = [
        Self::ShaftViewStarts,
        Self::ShaftViewEnds,
        Self::ShaftDoorSeals,
    ];
}

/// A catalogue entry: what the player sees and how the entry may be adjusted and is checked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Behaviour {
    /// The spec entry.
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

/// The catalogue entry for a spec entry.
#[must_use]
pub const fn behaviour(id: BehaviourId) -> Behaviour {
    match id {
        BehaviourId::ShaftViewStarts => Behaviour {
            id: BehaviourId::ShaftViewStarts,
            summary: "the way into the shaft prepares the flat view before it tilts",
            kind: Kind::Mechanic,
            switch: Switch::Fixed,
            checked: Checked::ByVectors,
        },
        BehaviourId::ShaftViewEnds => Behaviour {
            id: BehaviourId::ShaftViewEnds,
            summary: "leaving the shaft turns the screen back to its tiled view",
            kind: Kind::Mechanic,
            switch: Switch::Fixed,
            checked: Checked::ByVectors,
        },
        BehaviourId::ShaftDoorSeals => Behaviour {
            id: BehaviourId::ShaftDoorSeals,
            summary: "the shaft's escape setup makes the four door cells solid",
            kind: Kind::Mechanic,
            switch: Switch::Fixed,
            checked: Checked::ByVectors,
        },
    }
}
