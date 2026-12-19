use crate::fading::fades;
use crate::intro::state::{IntroStage, IntroState};
use render::light::{AtEnd, Due, FadeCount, FadeRow, Levels, Pace, Progress, Way};

use crate::intro::report::{IntroEvent, IntroReport, RETURNED_EQUIPMENT};
use crate::intro::scene::clear_scene;

const SLOW_PACE: u16 = 2;

pub const SLOW_BRIGHTENS: FadeRow = FadeRow {
    way: Way::Brighten,
    step: Levels::ONE,
    pace: Pace {
        restart: FadeCount::constant::<SLOW_PACE>(),
        due: Due::AtOne,
    },
    at_end: AtEnd::Settles,
};

pub const SLOW_DARKENS: FadeRow = FadeRow {
    way: Way::Darken,
    at_end: AtEnd::CountLeftAtBlack,
    ..SLOW_BRIGHTENS
};

pub const fn light_fades(state: &mut IntroState, row: FadeRow) -> Progress {
    fades(&mut state.brightness, &mut state.fade, row)
}

pub fn intro_ends(state: &mut IntroState, report: &mut IntroReport) {
    state.stage = IntroStage::Done;
    clear_scene(state);
    report
        .events
        .push(IntroEvent::EquipmentSet(RETURNED_EQUIPMENT));
}
