use crate::explosion::state::{ExplosionStage, ExplosionState};
use crate::hold::HoldFrames;
use types::Fixed;
use types::light::{FadeRow, Progress, ScreenLight, Way, fade};
use types::plane::fixed_at;

use crate::explosion::events::SceneEvent;
use crate::explosion::opening::STATION_BRIGHTENS;
use crate::hold::Rules;

pub const SCENE_BLACKS_OUT: FadeRow = FadeRow {
    way: Way::Darken,
    ..STATION_BRIGHTENS
};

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
        state.light = ScreenLight::FULL;
        state.fade = SCENE_BLACKS_OUT.begins();
    }
}

pub fn black_out(state: &mut ExplosionState) -> Vec<SceneEvent> {
    let faded = fade(state.light, state.fade, SCENE_BLACKS_OUT);
    state.light = faded.light;
    state.fade = faded.count;
    if faded.progress == Progress::Done {
        state.stage = ExplosionStage::Complete;
        return vec![SceneEvent::BeginZebesFlight];
    }
    Vec::new()
}
