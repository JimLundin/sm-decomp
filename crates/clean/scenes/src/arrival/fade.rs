use crate::arrival::state::{ArrivalStage, ArrivalState};
use render::light::{Progress, fade};

use crate::fade_rhythm::Rules;

impl ArrivalState {
    pub(crate) fn fade_in_frame(&mut self, rules: Rules) {
        let faded = fade(self.brightness, self.count, rules.picture_brightens());
        self.brightness = faded.light;
        self.count = faded.count;
        if faded.progress == Progress::Done {
            self.stage = ArrivalStage::Playing;
        }
    }
}
