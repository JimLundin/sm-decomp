//! The catalogue: one behaviour per spec entry, with its kind, its switch and how it is checked.

use types::{Checked, Kind, Switch};

/// A spec entry's id, by its name in the spec.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BehaviourId {
    /// §3 `Places`.
    Places,
    /// §3 `TheScriptsRun`.
    TheScriptsRun,
    /// §3 `PatternCells`.
    PatternCells,
    /// §3 `Regrowing`.
    Regrowing,
    /// §3 `RoomStart`.
    RoomStart,
    /// §4 `ScrollCells`.
    ScrollCells,
    /// §5 `CrumbleBlocks`.
    CrumbleBlocks,
    /// §5 `SpeedBlocks`.
    SpeedBlocks,
    /// §5 `BombBlocks`.
    BombBlocks,
    /// §5 `ShotBlocks`.
    ShotBlocks,
    /// §5 `SuperMissileBlocks`.
    SuperMissileBlocks,
    /// §5 `PowerBombBlocks`.
    PowerBombBlocks,
    /// §5 `BombsReveal`.
    BombsReveal,
    /// §5 `AnswersToHerMotion`.
    AnswersToHerMotion,
    /// §5 `BlocksMarkedNothing`.
    BlocksMarkedNothing,
    /// §5 `FullPlacesLetHerThrough`.
    FullPlacesLetHerThrough,
    /// §6 `WhatTheScreenRedraws`.
    WhatTheScreenRedraws,
    /// The spec entry `LinesInView`.
    LinesInView,
    /// The spec entry `OutOfViewEndsTheDraw`.
    OutOfViewEndsTheDraw,
    /// The spec entry `QueueLimits`.
    QueueLimits,
    /// The spec entry `DrawBuffer`.
    DrawBuffer,
    /// The spec entry `ShownAtTheFramesEnd`.
    ShownAtTheFramesEnd,
    /// §6 `Sounds`.
    Sounds,
    /// The spec entry `WhatHerMotionMeets`.
    WhatHerMotionMeets,
    /// The spec entry `DoorCells`.
    DoorCells,
    /// The spec entry `SlopeCells`.
    SlopeCells,
    /// The spec entry `StandIns`.
    StandIns,
    /// The spec entry `PastTheEdges`.
    PastTheEdges,
    /// The spec entry `DrawsByPlace`.
    DrawsByPlace,
}

/// A catalogue entry.
pub struct Behaviour {
    /// The spec entry.
    pub id: BehaviourId,
    /// What the player sees: the entry's summary.
    pub summary: &'static str,
    /// What kind of behaviour it is.
    pub kind: Kind,
    /// How it can be adjusted: `Parameter` for an entry whose rule is a row of the `Rules` (§2,
    /// "The rules' rows") or a drawing limit of them, `Fixed` for every other.
    pub switch: Switch,
    /// Whether vectors check it, or the original only.
    pub checked: Checked,
}

/// Every spec entry, in the spec's order.
pub const CATALOGUE: &[Behaviour] = &[
    Behaviour {
        id: BehaviourId::Places,
        summary: "at most 40 reactions run at once; each one started takes the highest free place.",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::TheScriptsRun,
        summary: "every frame, after her weapons and her moves, each running reaction counts down \
                  its wait; when the wait runs out its next steps run; a paused frame runs none of \
                  it.",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::PatternCells,
        summary: "a show changes each of its pattern's cells to what the pattern says, keeping its \
                  mark.",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::Regrowing,
        summary: "a block that grows back takes its kind's whole look, not the look it had, so a \
                  hidden block shows itself once it has grown back.",
        kind: Kind::Quirk,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::RoomStart,
        summary: "when a room starts, its placements take places in the room's order: the scroll \
                  cells keep theirs, the stand-ins leave theirs at once; and its screens take \
                  their kinds.",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::ScrollCells,
        summary: "touching a scroll cell changes screens the camera may show, in the same frame.",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::CrumbleBlocks,
        summary: "a crumble block falls away a few frames after she lands on it.",
        kind: Kind::Mechanic,
        switch: Switch::Parameter,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::SpeedBlocks,
        summary: "a speed block shatters as she dashes or shinesparks into it, and stops her \
                  otherwise.",
        kind: Kind::Mechanic,
        switch: Switch::Parameter,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::BombBlocks,
        summary: "a bomb block breaks under a bomb's or a power bomb's blast, or as she dashes, \
                  shinesparks or screw attacks into it.",
        kind: Kind::Mechanic,
        switch: Switch::Parameter,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::ShotBlocks,
        summary: "a shot block breaks under any of her weapons and under the grapple.",
        kind: Kind::Mechanic,
        switch: Switch::Parameter,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::SuperMissileBlocks,
        summary: "a super missile breaks a super missile block; a bomb shows it for what it is.",
        kind: Kind::Mechanic,
        switch: Switch::Parameter,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::PowerBombBlocks,
        summary: "a power bomb's blast breaks a power bomb block; a bomb shows it for what it is.",
        kind: Kind::Mechanic,
        switch: Switch::Parameter,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::BombsReveal,
        summary: "a bomb's blast shows a hidden crumble or speed block for what it is.",
        kind: Kind::Mechanic,
        switch: Switch::Parameter,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::AnswersToHerMotion,
        summary: "how each reacting cell meets her motion, touch by touch.",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::BlocksMarkedNothing,
        summary: "a cell marked `Nothing` reacts to nothing, but what would ask a block of its \
                  family to react still takes a place until the run, and a touch of one passes \
                  through; a cell marked `Inert` takes none; a cell marked `Other` is its part's, \
                  but for the place its mark may hold when she is inside it, and for the hits of \
                  the row for cells marked `Nothing` met as crumble blocks, which govern one met \
                  as them (at the reference rows, a blast on a block).",
        kind: Kind::Quirk,
        switch: Switch::Parameter,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::FullPlacesLetHerThrough,
        summary: "with every place taken, a cell whose row's touches ask it to react lets her \
                  through when she touches it.",
        kind: Kind::Quirk,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::WhatTheScreenRedraws,
        summary: "the cells a step writes, in order, for the screen.",
        kind: Kind::Output,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::LinesInView,
        summary: "a drawn line keeps only its cells near the screen.",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::OutOfViewEndsTheDraw,
        summary: "a line that isn't drawn ends its step's draw; the step's later lines are \
                  dropped.",
        kind: Kind::Quirk,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::QueueLimits,
        summary: "when many transfers are already queued for the frame's end, a line is dropped.",
        kind: Kind::Quirk,
        switch: Switch::Parameter,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::DrawBuffer,
        summary: "a frame's draws hold at most 64 blocks; a line that would pass them is dropped.",
        kind: Kind::Quirk,
        switch: Switch::Parameter,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::ShownAtTheFramesEnd,
        summary: "the lines a frame draws reach the screen at the frame's end, in the order drawn.",
        kind: Kind::Timing,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::Sounds,
        summary: "the sounds a script asks for, in order, each with its queue limit.",
        kind: Kind::Output,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::WhatHerMotionMeets,
        summary: "each cell meets her motion as its kind says.",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::DoorCells,
        summary: "a door's cell is open to her when its door leads to another room, and stops her \
                  otherwise.",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::SlopeCells,
        summary: "a slope cell meets her motion as its shape, mirrored by its flips.",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::StandIns,
        summary: "a stand-in stands for the cell its reach names, counted in the room's reading \
                  order.",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::PastTheEdges,
        summary: "her motion asks about a span of her body; its cells are found by counting along \
                  the room's rows from its first cell, so past the room's edges she can meet \
                  cells of another row, and one the count takes past the room's cells is outside \
                  it.",
        kind: Kind::Quirk,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::DrawsByPlace,
        summary: "another part's draw comes with its place, and is drawn at that place in the \
                  run's order.",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
];
