use types::file_select::{FadeWait, MenuPhase, MenuState};
use types::light::{FadeCount, FadeRow, Progress, ScreenLight, fade};

use crate::report::FrameReport;

pub fn frame(
    menu: &mut MenuState,
    screen: &mut ScreenLight,
    row: FadeRow,
    then: MenuPhase,
) -> FrameReport {
    let Some(count) = FadeCount::new(menu.fade_wait.0) else {
        menu.fade_wait = FadeWait(menu.fade_wait.0.saturating_sub(1));
        return FrameReport::NOTHING;
    };
    let fading = fade(*screen, count, row);
    *screen = fading.light;
    menu.fade_wait = FadeWait(fading.count.get());
    if fading.progress == Progress::Done {
        menu.phase = then;
    }
    FrameReport::NOTHING
}
