use types::explosion::{
    ExplosionStage, ExplosionState, FadeWait, HoldFrames, Light, PlaneAngle, PlaneZoom, Subpixels,
};

use crate::events::SceneEvent;
use crate::rules::Rules;

const DEPARTURE_DRIFT: Subpixels = Subpixels::whole(2);
const DEPARTURE_ZOOM_STEP: u16 = 16;

pub const fn depart(state: &mut ExplosionState, rules: Rules) {
    let pose = &mut state.pose;
    pose.scroll.x = pose.scroll.x.plus(DEPARTURE_DRIFT);
    pose.angle = PlaneAngle(pose.angle.0.wrapping_sub(1));
    match pose.zoom.0.checked_sub(DEPARTURE_ZOOM_STEP) {
        Some(zoom) => pose.zoom = PlaneZoom(zoom),
        None => state.stage = ExplosionStage::Holding(rules.hold_frames),
    }
}

pub const fn hold(state: &mut ExplosionState, left: HoldFrames) {
    if let Some(left) = left.counted_down() {
        state.stage = ExplosionStage::Holding(left);
    } else {
        state.stage = ExplosionStage::Dimming;
        state.light = Light::FULL;
        state.fade = FadeWait::OneFrame;
    }
}

pub fn black_out(state: &mut ExplosionState) -> Vec<SceneEvent> {
    if state.fade == FadeWait::OneFrame {
        state.fade = FadeWait::NoFrame;
        return Vec::new();
    }
    state.light = state.light.dimmer();
    if state.light == Light::Blanked {
        state.stage = ExplosionStage::Complete;
        state.fade = FadeWait::NoFrame;
        return vec![SceneEvent::BeginZebesFlight];
    }
    state.fade = FadeWait::OneFrame;
    Vec::new()
}
