use core::num;

use render::plane::{PlaneAngle, PlanePose};
use types::Fixed;

use crate::hold::Rules;
use crate::zebes::hold;
use crate::zebes::state::{ZebesStage, ZebesState};
use render::CinematicView;

const SHIFT_Y: Fixed = num::Wrapping(8_192);
const SHIFT_X_APPROACHING: i32 = -32_768;
const SHIFT_X_RECEDING: i32 = 8_192;

const BANK_ZOOM: u16 = 1_152;
const RIGHTWARD_ZOOM_STEP: i16 = 4;
const BANKING_ZOOM_STEP: i16 = 16;
const BANKED_ANGLE: PlaneAngle = PlaneAngle(224);
const LEFT_BOUND: i16 = -128;
const LEFTWARD_ZOOM_STEP: i16 = 32;
const VANISH_ZOOM: u16 = 8_192;

fn drift(pose: &mut PlanePose, shift_x: i32) {
    pose.scroll.x += num::Wrapping(shift_x.cast_unsigned());
    pose.scroll.y += SHIFT_Y;
}

pub(crate) fn rightward(state: &mut ZebesState) {
    let zoom = state.pose.zoom;
    drift(&mut state.pose, SHIFT_X_APPROACHING);
    if zoom.get() < BANK_ZOOM {
        state.pose.zoom = zoom.shifted(RIGHTWARD_ZOOM_STEP);
    } else {
        state.stage = ZebesStage::Banking;
    }
}

pub(crate) fn banking(state: &mut ZebesState) {
    drift(&mut state.pose, SHIFT_X_APPROACHING);
    if state.pose.whole_pixels().x < LEFT_BOUND {
        state.stage = ZebesStage::Leftward;
        return;
    }
    state.pose.zoom = state.pose.zoom.shifted(BANKING_ZOOM_STEP);
    if state.pose.angle != BANKED_ANGLE {
        state.pose.angle = state.pose.angle.turned(-1);
    }
}

pub(crate) fn leftward(state: &mut ZebesState, rules: Rules) {
    let zoom = state.pose.zoom;
    drift(&mut state.pose, SHIFT_X_RECEDING);
    if zoom.get() < VANISH_ZOOM {
        state.pose.zoom = zoom.shifted(LEFTWARD_ZOOM_STEP);
    } else {
        state.view = CinematicView::SpritesOnly;
        state.stage = hold::hold_begins(rules);
    }
}
