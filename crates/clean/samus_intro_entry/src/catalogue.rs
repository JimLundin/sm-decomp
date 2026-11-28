//! The catalogue: one behaviour for each entry of the spec.

use types::{Checked, Kind, Switch};

/// A spec entry, by its id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BehaviourId {
    /// The intro readies Samus while the opening still hides her.
    SamusEntersTheIntro,
    /// The played scenes use the lent missiles and the default controls.
    IntroLendsHerEquipment,
}

/// One behaviour of the catalogue.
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

/// Every behaviour, in the spec's order.
pub const CATALOGUE: [Behaviour; 2] = [
    Behaviour {
        id: BehaviourId::SamusEntersTheIntro,
        summary: "the intro readies Samus while the opening still hides her",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::IntroLendsHerEquipment,
        summary: "the played scenes use the lent missiles and the default controls, and the \
                  player's controls come back when the intro ends",
        kind: Kind::Mechanic,
        switch: Switch::Parameter,
        checked: Checked::ByVectors,
    },
];
