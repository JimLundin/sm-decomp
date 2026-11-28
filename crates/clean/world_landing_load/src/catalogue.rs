//! The catalogue: one behaviour per spec entry.

use enum_map::Enum;
use types::{Checked, Kind, Switch};

/// A spec entry's id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum)]
pub enum BehaviourId {
    /// The blank flight hands over to Crateria's Landing Site once a work opening comes.
    LoadSelectsCrateria,
    /// The view stays black while the load runs, showing the flight's last publication.
    LoadingStaysBlank,
    /// The landed view's display settings and its two prepared maps are made ready.
    LandedViewPrepared,
    /// The HUD graphics load in full, then the common sprite graphics, which a cut can split.
    LoadProgresses,
}

/// A catalogue entry.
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

/// The catalogue entry of `id`.
#[must_use]
pub const fn behaviour(id: BehaviourId) -> Behaviour {
    match id {
        BehaviourId::LoadSelectsCrateria => Behaviour {
            id: BehaviourId::LoadSelectsCrateria,
            summary: "The blank flight hands over to Crateria's Landing Site once a work opening comes.",
            kind: Kind::Mechanic,
            switch: Switch::Fixed,
            checked: Checked::ByVectors,
        },
        BehaviourId::LoadingStaysBlank => Behaviour {
            id: BehaviourId::LoadingStaysBlank,
            summary: "The view stays black while the load runs, showing the flight's last publication.",
            kind: Kind::Mechanic,
            switch: Switch::Fixed,
            checked: Checked::ByVectors,
        },
        BehaviourId::LandedViewPrepared => Behaviour {
            id: BehaviourId::LandedViewPrepared,
            summary: "The landed view's display settings and its two prepared maps are made ready.",
            kind: Kind::Mechanic,
            switch: Switch::Fixed,
            checked: Checked::ByVectors,
        },
        BehaviourId::LoadProgresses => Behaviour {
            id: BehaviourId::LoadProgresses,
            summary: "The HUD graphics load in full, then the common sprite graphics, which a cut can split.",
            kind: Kind::Mechanic,
            switch: Switch::Fixed,
            checked: Checked::ByVectors,
        },
    }
}
