use types::arrival::{ArrivalStage, ArrivalState, FadeFrames};
use types::brightness::Brightness;

use crate::rules::Rules;

pub fn fade_in_frame(state: &mut ArrivalState, rules: Rules) {
    picture_brightens(state, rules);
    play_begins(state);
}

fn picture_brightens(state: &mut ArrivalState, rules: Rules) {
    if let Some(count) = state.count.counted_down() {
        state.count = count;
        return;
    }
    state.count = rules.rhythm;
    if let Some(level) = state.brightness.level.brighter() {
        state.brightness = Brightness::shown(level);
    }
}

fn play_begins(state: &mut ArrivalState) {
    if state.brightness == Brightness::FULLY_UP {
        state.stage = ArrivalStage::Playing;
        state.count = FadeFrames::NONE;
    }
}
