//! The catalogue: one behaviour for each entry of the spec, with its kind, its switch and how
//! the spec checks it.

use enum_map::{Enum, EnumMap};
use types::{Checked, Kind, Switch};

/// An entry of the spec, by its id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum)]
pub enum BehaviourId {
    /// Each frame begins with every slot free.
    FrameBeginsEmpty,
    /// A picture's pieces take the next free slots, one each, in their order.
    WrappingDrawTakesTheNextSlots,
    /// A picture that runs past the table's last slot goes on from the first.
    WrappingDrawWraps,
    /// A capped picture fills the table and loses its pieces that don't fit.
    CappedDrawStopsWhenFull,
    /// A sprite placed by itself takes the next free slot.
    LoneSpriteTakesTheNextSlot,
    /// A sprite placed once the table is full lands in the table's size settings.
    PastTheEndLandsBeyond,
    /// A sprite past the table's reach is refused.
    PastTheReachRefused,
    /// When a frame's drawing ends, the slots it didn't reach show nothing.
    LeftoverSlotsShowNothing,
}

/// One entry of the catalogue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Behaviour {
    /// The spec entry it carries out.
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

/// The catalogue's rows, one for each spec entry.
const ROWS: [Behaviour; 8] = [
    Behaviour {
        id: BehaviourId::FrameBeginsEmpty,
        summary: "each frame begins with every slot free.",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::WrappingDrawTakesTheNextSlots,
        summary: "a picture's pieces take the next free slots, one each, in their order.",
        kind: Kind::Mechanic,
        switch: Switch::Parameter,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::WrappingDrawWraps,
        summary: "a picture that runs past the table's last slot goes on from the first, over \
                  the frame's first sprites, and the frame then shows only what came after the \
                  wrap.",
        kind: Kind::Quirk,
        switch: Switch::Parameter,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::CappedDrawStopsWhenFull,
        summary: "a capped picture fills the table and loses its pieces that don't fit.",
        kind: Kind::Mechanic,
        switch: Switch::Parameter,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::LoneSpriteTakesTheNextSlot,
        summary: "a sprite placed by itself takes the next free slot.",
        kind: Kind::Mechanic,
        switch: Switch::Parameter,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::PastTheEndLandsBeyond,
        summary: "a sprite placed once the table is full is not shown, and changes the size or \
                  placement of sixteen of the frame's sprites instead.",
        kind: Kind::Quirk,
        switch: Switch::Parameter,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::PastTheReachRefused,
        summary: "a sprite past the table's reach is refused, since the original's would land \
                  outside the sprite table.",
        kind: Kind::Output,
        switch: Switch::Parameter,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::LeftoverSlotsShowNothing,
        summary: "when a frame's drawing ends, the slots it didn't reach show nothing, and the \
                  next frame starts from the first slot.",
        kind: Kind::Mechanic,
        switch: Switch::Parameter,
        checked: Checked::ByVectors,
    },
];

/// The catalogue, one behaviour for each spec entry.
#[must_use]
pub fn catalogue() -> EnumMap<BehaviourId, Behaviour> {
    types::by_member(ROWS, |row| row.id)
}
