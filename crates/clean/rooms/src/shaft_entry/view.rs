use std::num::Wrapping;

use crate::shaft_entry::state::{
    AffineView, HoldTurns, RoomView, RotationDirection, RotationSample, RotationSeed, ScreenLines,
    ScreenMode, ViewSplit,
};
use types::ceres_shaft::ShaftView;
use types::{Pair, Px};

pub const HUD_LINES: ScreenLines = ScreenLines(31);

pub const SHAFT_PIVOT: Pair<Px> = Pair {
    x: Wrapping(128),
    y: Wrapping(1008),
};

pub const FIRST_HOLD: HoldTurns = HoldTurns(60);

const UNIT: i16 = 256;

pub const IDENTITY: [i16; 4] = [UNIT, 0, 0, UNIT];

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewStep {
    LineEffectsReleased,
    RoomBuilt,
    ShaftEntrySetup,
    ShaftExitSetup,
}

impl ViewStep {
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
