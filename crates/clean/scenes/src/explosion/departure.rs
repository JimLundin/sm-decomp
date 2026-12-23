use crate::explosion::state::{ExplosionStage, ExplosionState};
use crate::fading::fades;
use render::light::{FadeRow, Progress, ScreenLight, Way};
use render::plane::fixed_at;
use types::Fixed;
use types::program::Frames;

use crate::explosion::events::SceneEvent;
use crate::explosion::opening::STATION_BRIGHTENS;
use crate::hold::Rules;

pub(crate) const SCENE_BLACKS_OUT: FadeRow = FadeRow {
    way: Way::Darken,
    ..STATION_BRIGHTENS
};

const DEPARTURE_DRIFT: Fixed = fixed_at(2);
const DEPARTURE_ZOOM_STEP: i16 = 16;

pub(crate) fn depart(state: &mut ExplosionState, rules: Rules) {
    let pose = &mut state.pose;
    pose.scroll.x += DEPARTURE_DRIFT;
    pose.angle = pose.angle.turned(-1);
    if pose.zoom.get() >= DEPARTURE_ZOOM_STEP.cast_unsigned() {
        pose.zoom = pose.zoom.shifted(-DEPARTURE_ZOOM_STEP);
    } else {
        state.stage = ExplosionStage::Holding(rules.hold_frames);
    }
}

pub(crate) const fn hold(state: &mut ExplosionState, left: Frames) {
    if let Some(remaining) = left.less_one() {
        state.stage = ExplosionStage::Holding(remaining);
    } else {
        state.stage = ExplosionStage::Dimming;
        state.light = ScreenLight::FULL;
        state.fade = SCENE_BLACKS_OUT.begins();
    }
}

pub(crate) fn black_out(state: &mut ExplosionState) -> Vec<SceneEvent> {
    if fades(&mut state.light, &mut state.fade, SCENE_BLACKS_OUT) == Progress::Done {
        state.stage = ExplosionStage::Complete;
        Vec::from([SceneEvent::BeginZebesFlight])
    } else {
        Vec::new()
    }
}
