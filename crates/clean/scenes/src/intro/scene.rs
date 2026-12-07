use crate::intro::state::{ClickTurn, Glows, IntroStage, IntroState, Pan};

use crate::intro::report::{IntroEvent, IntroReport, TextTiles};

pub const SETTLED_PICTURE_HEIGHT: i16 = 8;

pub fn clear_scene(state: &mut IntroState) {
    state.dissolve = 0;
    state.pan = Pan::AT_REST;
    state.height = 0;
    state.baby = None;
    state.page = None;
    state.eyes = None;
    state.caret = None;
    state.glows = Glows::none();
    state.click = ClickTurn::Off;
}

pub fn return_cued(
    state: &mut IntroState,
    shows: IntroStage,
    pending: IntroStage,
    report: &mut IntroReport,
) {
    if state.stage == shows {
        state.stage = pending;
        report
            .events
            .push(IntroEvent::TextUpdates(TextTiles::Paused));
    }
}
