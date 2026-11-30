use types::Fixed;
use types::explosion::{ExplosionStage, ExplosionState, FadeWait, HoldFrames, Light};
use types::plane::fixed_at;

use crate::events::SceneEvent;
use crate::rules::Rules;

const DEPARTURE_DRIFT: Fixed = fixed_at(2);
const DEPARTURE_ZOOM_STEP: i16 = 16;

pub fn depart(state: &mut ExplosionState, rules: Rules) {
    let pose = &mut state.pose;
    pose.scroll.x += DEPARTURE_DRIFT;
    pose.angle = pose.angle.turned(-1);
    if pose.zoom.get() >= DEPARTURE_ZOOM_STEP.cast_unsigned() {
        pose.zoom = pose.zoom.shifted(-DEPARTURE_ZOOM_STEP);
    } else {
        state.stage = ExplosionStage::Holding(rules.hold_frames);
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
