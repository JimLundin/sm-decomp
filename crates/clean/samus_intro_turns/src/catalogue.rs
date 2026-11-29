//! The catalogue: one behaviour per spec entry.

use types::{Checked, Kind, Switch};

/// A spec entry, by its id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BehaviourId {
    /// A newly created Samus remembers only where and how she was made.
    IntroSamusCreated,
    /// The body's size is sampled before the turn's input and pose changes.
    SampleIntroBody,
    /// Resolved pose choices and explicit placements are recorded.
    RememberIntroPose,
    /// The phase a turn begins in decides which item controls and weapons it runs.
    FinishIntroControlTurn,
}

/// A catalogue entry: a spec entry's id, summary, kind, switch and how it is checked.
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

/// Every spec entry, in the spec's order.
pub const CATALOGUE: [Behaviour; 4] = [
    Behaviour {
        id: BehaviourId::IntroSamusCreated,
        summary: "a newly created Samus remembers only where and how she was made, and has no \
                  body size yet",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::SampleIntroBody,
        summary: "show the body's size sampled before this turn's input and pose changes",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::RememberIntroPose,
        summary: "record resolved pose choices and explicit placements",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::FinishIntroControlTurn,
        summary: "the phase a turn begins in decides whether it enters under recorded control, \
                  and so which of her item controls and weapons it runs",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
];
