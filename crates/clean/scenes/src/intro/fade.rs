use crate::fading::fades;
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
    at_end: AtEnd::CountLeftAtBlack,
    ..SLOW_BRIGHTENS
};

pub(crate) const fn light_fades(state: &mut IntroState, row: FadeRow) -> Progress {
    fades(&mut state.brightness, &mut state.fade, row)
}

impl IntroState {
    pub(crate) fn intro_ends(&mut self, report: &mut IntroReport) {
        self.stage = IntroStage::Done;
        self.clear_scene();
        report
            .events
            .push(IntroEvent::EquipmentSet(RETURNED_EQUIPMENT));
    }
}
