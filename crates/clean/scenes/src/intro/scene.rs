use crate::intro::state::{ClickTurn, Glows, IntroStage, IntroState, Pan};

use crate::intro::report::{IntroEvent, IntroReport, TextTiles};

pub(crate) const SETTLED_PICTURE_HEIGHT: i16 = 8;

impl IntroState {
    pub(crate) fn clear_scene(&mut self) {
        self.dissolve = 0;
        self.pan = Pan::AT_REST;
        self.height = 0;
        self.baby = None;
        self.page = None;
        self.eyes = None;
        self.caret = None;
        self.glows = Glows::none();
        self.click = ClickTurn::Off;
    }

    pub(crate) fn return_cued(
        &mut self,
        shows: IntroStage,
        pending: IntroStage,
        report: &mut IntroReport,
    ) {
        if self.stage == shows {
            self.stage = pending;
            report
                .events
                .push(IntroEvent::TextUpdates(TextTiles::Paused));
        }
    }
}
