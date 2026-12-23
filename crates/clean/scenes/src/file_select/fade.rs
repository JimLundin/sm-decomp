use crate::file_select::phase::MenuPhase;
use crate::file_select::state::MenuState;
use render::light::{FadeRow, Progress, ScreenLight};

use crate::fading::fades;
use crate::file_select::report::FileSelectReport;

impl MenuState {
    pub(crate) fn fade(
        &mut self,
        screen: &mut ScreenLight,
        row: FadeRow,
        then: MenuPhase,
    ) -> FileSelectReport {
        if fades(screen, &mut self.fade_wait, row) == Progress::Done {
            self.phase = then;
        }
        FileSelectReport::NOTHING
    }
}
