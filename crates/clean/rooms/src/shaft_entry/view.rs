use std::num::Wrapping;

use crate::doors::{DoorRule, PassageLineEffects, Report};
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
    affine: AffineView::On,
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

#[must_use]
pub const fn split_ended(view: RoomView) -> RoomView {
    RoomView {
        split: ViewSplit::Unsplit,
        ..view
    }
}

#[must_use]
pub const fn after_passage_cut(view: RoomView, report: &Report) -> RoomView {
    if matches!(report.lines_end, PassageLineEffects::End) {
        split_ended(view)
    } else {
        view
    }
}

#[must_use]
pub const fn affine_off(view: RoomView) -> RoomView {
    RoomView {
        affine: AffineView::Off,
        ..view
    }
}

#[must_use]
pub const fn after_door_setup(view: RoomView, rule: DoorRule) -> RoomView {
    match rule {
        DoorRule::ToCeresElevatorShaft => SHAFT_ENTRY_VIEW,
        DoorRule::FromCeresElevatorShaft => RoomView {
            affine: AffineView::Off,
            mode: ScreenMode::Tiled,
            ..view
        },
        DoorRule::Nothing => view,
    }
}
