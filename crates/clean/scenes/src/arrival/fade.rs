use crate::arrival::state::{ArrivalStage, ArrivalState};
use crate::fading::fades;
use render::light::Progress;

use crate::fade_rhythm::Rules;

pub(crate) fn fade_in_frame(state: &mut ArrivalState, rules: Rules) {
    if fades(
        &mut state.brightness,
        &mut state.count,
        rules.picture_brightens(),
    ) == Progress::Done
    {
        state.stage = ArrivalStage::Playing;
    }
}
