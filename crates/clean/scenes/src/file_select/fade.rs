use crate::file_select::state::MenuState;
use types::file_select::MenuPhase;
use types::light::{FadeRow, Progress, ScreenLight};

use crate::fading::fades;
use crate::file_select::report::FileSelectReport;

pub fn frame(
    menu: &mut MenuState,
    screen: &mut ScreenLight,
    row: FadeRow,
    then: MenuPhase,
) -> FileSelectReport {
    if fades(screen, &mut menu.fade_wait, row) == Progress::Done {
        menu.phase = then;
    }
    FileSelectReport::NOTHING
}
