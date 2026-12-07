use crate::intro::state::{IntroStage, IntroState};
use types::light::{AtEnd, Due, FadeCount, FadeRow, Levels, Pace, Progress, Way, fade};

use crate::intro::report::{Equipment, IntroEvent, IntroReport};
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
    let faded = fade(state.brightness, state.fade, row);
    state.brightness = faded.light;
    state.fade = faded.count;
    faded.progress
}

pub fn intro_ends(state: &mut IntroState, report: &mut IntroReport) {
    state.stage = IntroStage::Done;
    clear_scene(state);
    report
        .events
        .push(IntroEvent::EquipmentSet(Equipment::RETURNED));
}
