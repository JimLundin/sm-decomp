//! The shaft's view: flat and split under the HUD on the way in, tiled again on the way out.

use std::num::Wrapping;

use types::ceres_shaft::ShaftView;
use types::shaft_entry::{
    AffineView, HoldTurns, RoomView, RotationDirection, RotationSample, RotationSeed, ScreenLines,
    ScreenMode, ViewSplit,
};
use types::{Pair, Px};

/// Spec: `ShaftViewStarts`. Lines of the HUD's tiled mode above the room.
pub const HUD_LINES: ScreenLines = ScreenLines(31);

/// Spec: `ShaftViewStarts`. The shaft pivot, in whole pixels from the room transform's origin.
pub const SHAFT_PIVOT: Pair<Px> = Pair {
    x: Wrapping(128),
    y: Wrapping(1008),
};

/// Spec: `ShaftViewStarts`. Whole turns the rotation holds before its first table sample.
pub const FIRST_HOLD: HoldTurns = HoldTurns(60);

/// One in signed 8.8.
const UNIT: i16 = 256;

/// Spec: `ShaftViewStarts`. The identity matrix in A, B, C, D order: the shaft upright.
pub const IDENTITY: [i16; 4] = [UNIT, 0, 0, UNIT];

/// Spec: `ShaftViewStarts`. The view the shaft's entry setup leaves, whatever came before.
///
/// The affine view on with its mode requested, the identity matrix at the shaft pivot, the
/// rotation seeded at the centred sample turning clockwise next after its hold, and 31 lines
/// of the HUD's tiled mode before the room mode.
///
/// The HUD's mode, the affine outside and mirror settings and the scroll aren't the setup's:
/// it leaves them as they were.
pub const SHAFT_ENTRY_VIEW: RoomView = RoomView {
    mode: ScreenMode::Affine,
    affine: AffineView::Enabled,
    transform: ShaftView {
        pivot: SHAFT_PIVOT,
        matrix: IDENTITY,
    },
    split: ViewSplit::HudAbove(HUD_LINES),
    rotation: RotationSeed {
        sample: RotationSample::Centre,
        next: RotationDirection::Clockwise,
        hold: FIRST_HOLD,
    },
};

/// A step of room loading that changes the room's view.
///
/// In a passage they come in this order: the line effects go as the passage takes the
/// arrival, then the destination room is built, then the doorway's setup runs. As the game
/// starts in the shaft, room loading runs the entry setup on its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewStep {
    /// Spec: `ShaftViewEnds`. The passage lets the room's line effects go, at every doorway.
    LineEffectsReleased,
    /// Spec: `ShaftViewEnds`. The passage has built the next room, whichever room it is.
    RoomBuilt,
    /// Spec: `ShaftViewStarts`. The shaft's entry setup, in the passage or as the game starts.
    ShaftEntrySetup,
    /// Spec: `ShaftViewEnds`. The passage reaches the exit setup from the shaft.
    ShaftExitSetup,
}

impl ViewStep {
    /// The view after this step. What a step doesn't name keeps its value: the room mode
    /// request, the matrix, the pivot and the rotation seed carry across rooms until a door
    /// setup changes them.
    #[must_use]
    pub const fn apply(self, view: RoomView) -> RoomView {
        match self {
            Self::LineEffectsReleased => RoomView {
                split: ViewSplit::Unsplit,
                ..view
            },
            Self::RoomBuilt => RoomView {
                affine: AffineView::Disabled,
                ..view
            },
            Self::ShaftEntrySetup => SHAFT_ENTRY_VIEW,
            Self::ShaftExitSetup => RoomView {
                affine: AffineView::Disabled,
                mode: ScreenMode::Tiled,
                ..view
            },
        }
    }
}
