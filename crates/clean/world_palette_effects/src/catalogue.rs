//! The catalogue: one behaviour for each entry of the colour effects' spec.

use enum_map::{Enum, EnumMap};
use types::{Checked, Kind, Switch};

/// One entry of the spec, by its id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum)]
pub enum BehaviourId {
    /// A requested effect starts in the first free place; a stop frees every place.
    EffectStarts,
    /// Each finished frame, an effect whose sample is due shows its next one.
    SampleShows,
    /// After its last sample an effect starts over or ends.
    AfterTheLastSample,
    /// A cut the domain can't play is refused whole.
    RefusedInput,
}

/// A behaviour of the model: what the player sees, what kind of rule it is, how it can be
/// adjusted and how the spec checks it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Behaviour {
    /// Its spec entry.
    pub id: BehaviourId,
    /// What the player sees.
    pub summary: &'static str,
    /// What kind of rule it is.
    pub kind: Kind,
    /// How it can be adjusted.
    pub switch: Switch,
    /// How the spec checks it.
    pub checked: Checked,
}

impl BehaviourId {
    /// Its catalogue entry. `RefusedInput`'s spec kind is "boundary", which `Kind` has no case
    /// for; it is listed as a mechanic of the domain's boundary.
    #[must_use]
    pub const fn behaviour(self) -> Behaviour {
        match self {
            Self::EffectStarts => Behaviour {
                id: Self::EffectStarts,
                summary: "a requested effect starts in the first free place, and waits for no \
                          frame to show",
                kind: Kind::Mechanic,
                switch: Switch::Parameter,
                checked: Checked::ByVectors,
            },
            Self::SampleShows => Behaviour {
                id: Self::SampleShows,
                summary: "each finished frame, an effect whose sample is due shows its next one; \
                          otherwise its colours hold",
                kind: Kind::Mechanic,
                switch: Switch::Fixed,
                checked: Checked::ByVectors,
            },
            Self::AfterTheLastSample => Behaviour {
                id: Self::AfterTheLastSample,
                summary: "when its last sample's duration has passed, an effect either starts \
                          over or ends, leaving its last colours on screen and freeing its place",
                kind: Kind::Mechanic,
                switch: Switch::Fixed,
                checked: Checked::ByVectors,
            },
            Self::RefusedInput => Behaviour {
                id: Self::RefusedInput,
                summary: "a cut whose requests or State the domain can't play is refused whole, \
                          before anything changes",
                kind: Kind::Mechanic,
                switch: Switch::Fixed,
                checked: Checked::ByVectors,
            },
        }
    }
}

/// Every behaviour, by its spec entry.
#[must_use]
pub fn catalogue() -> EnumMap<BehaviourId, Behaviour> {
    EnumMap::from_fn(BehaviourId::behaviour)
}
