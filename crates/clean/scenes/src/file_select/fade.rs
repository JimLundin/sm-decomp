use crate::file_select::phase::MenuPhase;
use crate::file_select::state::MenuState;
use render::light::{FadeRow, Progress, ScreenLight, fade};

use crate::file_select::report::FileSelectReport;

pub(crate) struct MenuFrame {
    pub report: FileSelectReport,
    pub screen: ScreenLight,
}

impl MenuState {
    pub(crate) fn fade(&mut self, screen: ScreenLight, row: FadeRow, then: MenuPhase) -> MenuFrame {
        let fading = fade(screen, self.fade_wait, row);
        self.fade_wait = fading.count;
        if fading.progress == Progress::Done {
            self.phase = then;
        }
        MenuFrame {
            report: FileSelectReport::NOTHING,
            screen: fading.light,
        }
    }
}
