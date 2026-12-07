use crate::arrival::state::{ArrivalStage, ArrivalState};
use types::light::{Progress, fade};

use crate::arrival::rules::Rules;

pub fn fade_in_frame(state: &mut ArrivalState, rules: Rules) {
    let faded = fade(state.brightness, state.count, rules.picture_brightens());
    state.brightness = faded.light;
    state.count = faded.count;
    if faded.progress == Progress::Done {
        state.stage = ArrivalStage::Playing;
    }
}
