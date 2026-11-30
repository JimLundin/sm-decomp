use types::zebes::{FlightView, PlaneAngle, PlanePose, PlaneZoom, ZebesStage, ZebesState};

use crate::hold;
use crate::rules::Rules;

const SHIFT_Y: i32 = 8_192;
const SHIFT_X_APPROACHING: i32 = -32_768;
const SHIFT_X_RECEDING: i32 = 8_192;

const BANK_ZOOM: u16 = 1_152;
const RIGHTWARD_ZOOM_STEP: u16 = 4;
const BANKING_ZOOM_STEP: u16 = 16;
const BANKED_ANGLE: PlaneAngle = PlaneAngle(224);
const LEFT_BOUND: i16 = -128;
const LEFTWARD_ZOOM_STEP: u16 = 32;
const VANISH_ZOOM: u16 = 8_192;

const fn drift(pose: &mut PlanePose, shift_x: i32) {
    pose.scroll.x = pose.scroll.x.moved(shift_x);
    pose.scroll.y = pose.scroll.y.moved(SHIFT_Y);
}

const fn grow(zoom: &mut PlaneZoom, step: u16) {
    zoom.0 = zoom.0.saturating_add(step);
}

pub const fn rightward(state: &mut ZebesState) {
    let zoom = state.pose.zoom.0;
    drift(&mut state.pose, SHIFT_X_APPROACHING);
    if zoom < BANK_ZOOM {
        grow(&mut state.pose.zoom, RIGHTWARD_ZOOM_STEP);
    } else {
        state.stage = ZebesStage::Banking;
    }
}

pub const fn banking(state: &mut ZebesState) {
    drift(&mut state.pose, SHIFT_X_APPROACHING);
    let horizontal_position = state.pose.scroll.x.pixel;
    if horizontal_position < LEFT_BOUND {
        state.stage = ZebesStage::Leftward;
        return;
    }
    grow(&mut state.pose.zoom, BANKING_ZOOM_STEP);
    if state.pose.angle.0 != BANKED_ANGLE.0 {
        state.pose.angle = PlaneAngle(state.pose.angle.0.wrapping_sub(1));
    }
}

pub const fn leftward(state: &mut ZebesState, rules: Rules) {
    let zoom = state.pose.zoom.0;
    drift(&mut state.pose, SHIFT_X_RECEDING);
    if zoom < VANISH_ZOOM {
        grow(&mut state.pose.zoom, LEFTWARD_ZOOM_STEP);
    } else {
        state.view = FlightView::SpritesOnly;
        state.stage = hold::hold_begins(rules);
    }
}
