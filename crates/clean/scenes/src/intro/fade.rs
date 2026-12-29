use crate::intro::state::{IntroStage, IntroState};
use render::light::{AtEnd, Due, FadeCount, FadeRow, Levels, Pace, Progress, Way};

use crate::intro::report::{IntroEvent, IntroReport, RETURNED_EQUIPMENT};

const SLOW_PACE: u16 = 2;

pub(crate) const SLOW_BRIGHTENS: FadeRow = FadeRow {
    way: Way::Brighten,
    step: Levels::ONE,
    pace: Pace {
        restart: FadeCount::constant::<SLOW_PACE>(),
        due: Due::AtOne,
    },
    at_end: AtEnd::Settles,
};

pub(crate) const SLOW_DARKENS: FadeRow = FadeRow {
    way: Way::Darken,
    at_end: AtEnd::BlackCountsDown,
    ..SLOW_BRIGHTENS
};

impl IntroState {
    pub(crate) const fn light_fades(&mut self, row: FadeRow) -> Progress {
        let fading = render::light::fade(self.brightness, self.fade, row);
        self.brightness = fading.light;
        self.fade = fading.count;
        fading.progress
    }

    pub(crate) fn intro_ends(&mut self, report: &mut IntroReport) {
        self.stage = IntroStage::Done;
        self.clear_scene();
        report
            .events
            .push(IntroEvent::EquipmentSet(RETURNED_EQUIPMENT));
    }
}
