//! What the sprite budget shares: the draws a frame hands it, in the order the frame makes
//! them, and the slots used so far, which the engine carries between draws and may save and
//! restore.

use serde::{Deserialize, Serialize};

/// A picture's whole count of pieces, 0 to 65,535; also a count of a draw's pieces placed
/// nowhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Pieces(pub u16);

/// How a drawing domain has its sprites placed in the frame's sprite table. Each domain chooses
/// its pictures' placing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Placing {
    /// Spec: `WrappingDrawWraps`. A picture that runs on from the table's start.
    Wrapping,
    /// Spec: `CappedDrawStopsWhenFull`. A picture that stops at the table's end.
    Capped,
    /// Spec: `LoneSpriteTakesTheNextSlot`. One sprite by itself.
    Lone,
}

/// One draw of the frame, handed over in the order the frame makes them: a picture with its
/// placing and its count of pieces, or one sprite by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Draw {
    /// A picture of this many pieces that runs on from the table's start.
    Wrapping(Pieces),
    /// A picture of this many pieces that stops at the table's end.
    Capped(Pieces),
    /// One sprite by itself, with no count.
    Lone,
}

impl Draw {
    /// The draw's placing.
    #[must_use]
    pub const fn placing(self) -> Placing {
        match self {
            Self::Wrapping(_) => Placing::Wrapping,
            Self::Capped(_) => Placing::Capped,
            Self::Lone => Placing::Lone,
        }
    }
}

/// The sprite budget's whole State: the slots taken so far this frame, from 0 to the table's
/// reach (its slots and one more for every sixteen of them).
///
/// A caller may set it to any count the table's rules allow and read it back. A count past the
/// table's end arises only after pieces placed past it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct SlotsUsed(pub u16);

impl SlotsUsed {
    /// Spec: `FrameBeginsEmpty`. No slot taken yet: every slot free.
    pub const NONE: Self = Self(0);
}
