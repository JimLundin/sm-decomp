use types::file_select::{MenuPhase, MenuState};
use types::light::{FadeRow, Progress, ScreenLight, fade};

use crate::file_select::report::FileSelectReport;

pub fn frame(
    menu: &mut MenuState,
    screen: &mut ScreenLight,
    row: FadeRow,
    then: MenuPhase,
) -> FileSelectReport {
    let fading = fade(*screen, menu.fade_wait, row);
    *screen = fading.light;
    menu.fade_wait = fading.count;
    if fading.progress == Progress::Done {
        menu.phase = then;
    }
    FileSelectReport::NOTHING
}
