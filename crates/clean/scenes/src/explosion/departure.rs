use crate::explosion::state::{ExplosionStage, ExplosionState};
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

impl ExplosionState {
    pub(crate) fn depart(&mut self, rules: Rules) {
        let pose = self.pose;
        let moving = PlanePose {
            scroll: Pair {
                x: pose.scroll.x + DEPARTURE_DRIFT,
                y: pose.scroll.y,
            },
            angle: pose.angle.turned(-1),
            zoom: pose.zoom,
        };
        self.pose = if moving.zoom.get() >= DEPARTURE_ZOOM_STEP.cast_unsigned() {
            PlanePose {
                zoom: moving.zoom.shifted(-DEPARTURE_ZOOM_STEP),
                ..moving
            }
        } else {
            self.stage = ExplosionStage::Holding(rules.hold_frames);
            moving
        };
    }

    pub(crate) const fn hold(&mut self, left: Frames) {
        let next = match left.less_one() {
            Some(remaining) => ExplosionStage::Holding(remaining),
            None => {
                self.light = ScreenLight::FULL;
                self.fade = SCENE_BLACKS_OUT.begins();
                ExplosionStage::Dimming
            }
        };
        self.stage = next;
    }

    pub(crate) fn black_out(&mut self) -> Vec<SceneEvent> {
        if self.fade_light(SCENE_BLACKS_OUT) == Progress::Done {
            self.stage = ExplosionStage::Complete;
            Vec::from([SceneEvent::BeginZebesFlight])
        } else {
            Vec::new()
        }
    }

    pub(crate) const fn fade_light(&mut self, row: FadeRow) -> Progress {
        let fading = render::light::fade(self.light, self.fade, row);
        self.light = fading.light;
        self.fade = fading.count;
        fading.progress
    }
}
