use crate::explosion::state::{ExplosionStage, ExplosionState};
use crate::fading::fades;
use render::light::{FadeRow, Progress, ScreenLight, Way};
use render::plane::{PlanePose, fixed_at};
use types::Fixed;
use types::Pair;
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
    let pose = state.pose;
    let moving = PlanePose {
        scroll: Pair {
            x: pose.scroll.x + DEPARTURE_DRIFT,
            y: pose.scroll.y,
        },
        angle: pose.angle.turned(-1),
        zoom: pose.zoom,
    };
    state.pose = if moving.zoom.get() >= DEPARTURE_ZOOM_STEP.cast_unsigned() {
        PlanePose {
            zoom: moving.zoom.shifted(-DEPARTURE_ZOOM_STEP),
            ..moving
        }
    } else {
        state.stage = ExplosionStage::Holding(rules.hold_frames);
        moving
    };
}

pub(crate) const fn hold(state: &mut ExplosionState, left: Frames) {
    let next = match left.less_one() {
        Some(remaining) => ExplosionStage::Holding(remaining),
        None => {
            state.light = ScreenLight::FULL;
            state.fade = SCENE_BLACKS_OUT.begins();
            ExplosionStage::Dimming
        }
    };
    state.stage = next;
}

pub(crate) fn black_out(state: &mut ExplosionState) -> Vec<SceneEvent> {
    if fades(&mut state.light, &mut state.fade, SCENE_BLACKS_OUT) == Progress::Done {
        state.stage = ExplosionStage::Complete;
        Vec::from([SceneEvent::BeginZebesFlight])
    } else {
        Vec::new()
    }
}
