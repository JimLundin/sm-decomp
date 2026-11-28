//! What the camera reads each frame (Spec: §1.3): her motion's outputs, the room, what sets the
//! lead setting and whether time is stopped; and how it reads her going backwards and rising
//! from them (Spec: GoingBackwards, HeldFrames).

use serde::{Deserialize, Serialize};
use types::{Facing, PlacementY, Position};

use crate::room::Room;

/// The lead setting: which lead the view keeps from her (Spec: LeadingHer, TheLeadSetting).
///
/// It is `Ahead` at the start of play and whenever a room is built, unless a boss sets another.
/// Listed alphabetically; the order means nothing. The leads each gives are in `Rules`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum LeadSetting {
    /// The view shows more of the way she travels: in the reference profile she is 96 px from the
    /// view's edge behind her.
    #[default]
    Ahead,
    /// She is kept near the view's left edge, whichever way she travels: 32 px from it in the
    /// reference profile.
    KeepLeft,
    /// She is kept near the view's right edge, whichever way she travels: 224 px from its left
    /// edge in the reference profile.
    KeepRight,
    /// In the reference profile she is 64 px from the view's left edge when she travels right, so
    /// it shows more ahead of her than `Ahead` does, and 80 px when she travels left, so it shows
    /// less.
    Near,
}

/// What changes the lead setting on a frame (Spec: TheLeadSetting): the room's loading building a
/// room (the doors' `BuildRoom`), and a boss setting a lead (the enemies').
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct LeadChanges {
    /// Whether a room is built this frame.
    pub room_built: bool,
    /// The lead a boss sets this frame, if one does.
    pub boss_sets: Option<LeadSetting>,
}

impl LeadChanges {
    /// A frame that changes nothing of the lead setting.
    pub const NONE: Self = Self {
        room_built: false,
        boss_sets: None,
    };

    /// The lead setting after this frame's changes, from `lead`, the one it found (Spec:
    /// TheLeadSetting). Building a room puts it back to `Ahead`; a boss's lead comes after the
    /// building, so on a frame with both the boss's holds; with neither it stays.
    pub(crate) fn applied(self, lead: LeadSetting) -> LeadSetting {
        let built = if self.room_built {
            LeadSetting::Ahead
        } else {
            lead
        };
        self.boss_sets.unwrap_or(built)
    }
}

/// The three things that each turn the way she travels round against her facing, and that count
/// as one together (Spec: GoingBackwards).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct TurnsRound {
    /// She skids (her motion's output).
    pub skid: bool,
    /// She moonwalks (her pose).
    pub moonwalk: bool,
    /// A knockback's push moves her (samus-movement's `Push`).
    pub push: bool,
}

impl TurnsRound {
    /// Whether any of the three holds: two or three together turn her round once.
    const fn any(self) -> bool {
        self.skid || self.moonwalk || self.push
    }
}

/// Her motion's outputs the camera reads on a frame her motion runs (Spec: HeldFrames).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct MotionOutputs {
    /// The y a placement put her at this frame, if any: where pose fit or a change of shape
    /// placed her. This pixel replaces the remembered y pixel, keeping its old fraction; with
    /// none, following reads the unchanged remembered centre (Spec: Remembering,
    /// RememberedHeightFraction).
    pub placed: Option<PlacementY>,
    /// The skid, the moonwalk and the push (Spec: GoingBackwards).
    pub turns: TurnsRound,
    /// Whether she is in her backward leap (her motion's `Leaping`), which keeps her facing while
    /// she travels against it (Spec: GoingBackwards).
    pub leap: bool,
    /// Whether she is rising: from the rise's start until it ends, a rise at 0 and the frame that
    /// spends the rise included; the knockback's while its push moves her (Spec: AimingHeight).
    pub rising: bool,
}

impl MotionOutputs {
    /// How the camera reads her from these outputs (Spec: GoingBackwards). Out of her backward
    /// leap she goes backwards when the skid, the moonwalk or the push turns her round; in it she
    /// goes backwards when none does, the leap travelling against her facing, and forwards when
    /// one turns her round a second time.
    const fn reading(self) -> Reading {
        Reading {
            backwards: self.turns.any() != self.leap,
            rising: self.rising,
        }
    }
}

/// Whether her motion runs this frame, and what it reports when it does (Spec: HeldFrames).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Motion {
    /// Her motion runs: its outputs. A frame she rides the elevator is one of these.
    Runs(MotionOutputs),
    /// Her motion doesn't run: samus-movement's step doesn't, the pad holding her. Nothing
    /// placed her, and the camera reads her as it last read her.
    Held,
}

impl Motion {
    /// How the camera reads her this frame, given `last`, how it last read her (Spec: HeldFrames):
    /// from the outputs on a frame her motion runs, as it last read her on a held one.
    pub(crate) const fn reading(self, last: Reading) -> Reading {
        match self {
            Self::Runs(outputs) => outputs.reading(),
            Self::Held => last,
        }
    }

    /// The y a placement put her at this frame: none on a held frame (Spec: HeldFrames,
    /// Remembering).
    pub(crate) const fn placed(self) -> Option<PlacementY> {
        match self {
            Self::Runs(outputs) => outputs.placed,
            Self::Held => None,
        }
    }
}

/// How the camera reads her: whether she goes backwards and whether she rises.
///
/// Spec: GoingBackwards, AimingHeight. The camera remembers it from the last frame her motion ran (Spec:
/// HeldFrames); at the start of play it is neither, its default.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct Reading {
    /// She travels against her facing, which turns the lead round (Spec: LeadingHer).
    pub backwards: bool,
    /// She rises, which aims the view at the rising height (Spec: AimingHeight).
    pub rising: bool,
}

/// What the camera reads of her this frame (Spec: §1.3).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Samus {
    /// Her position, after everything that moved her this frame, read on every frame.
    pub position: Position,
    /// Which way she faces, read on every frame (Spec: LeadingHer).
    pub facing: Facing,
    /// Whether her motion runs, and its outputs when it does (Spec: HeldFrames).
    pub motion: Motion,
}

/// One frame's inputs (Spec: §1.3).
#[derive(Clone, Copy, Debug)]
pub struct Frame<'a> {
    /// What the camera reads of her.
    pub samus: Samus,
    /// The room she is in.
    pub room: &'a Room,
    /// What changes the lead setting this frame, before the camera follows (Spec: TheLeadSetting).
    pub lead: LeadChanges,
    /// Whether time is stopped, which keeps the view from settling (Spec: TimeStopped).
    pub time_stopped: bool,
}
