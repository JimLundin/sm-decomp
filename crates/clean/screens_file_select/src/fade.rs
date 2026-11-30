use types::file_select::{FadeWait, MenuPace, MenuPhase, MenuState, WayOut};
use types::light::{Level, ScreenLight};

use crate::report::FrameReport;

const fn level_due(menu: &mut MenuState, pace: MenuPace) -> bool {
    if let Some(left) = menu.fade_wait.0.checked_sub(1) {
        menu.fade_wait = FadeWait(left);
        false
    } else {
        menu.fade_wait = pace.wait();
        true
    }
}

pub fn brighten(menu: &mut MenuState, screen: &mut ScreenLight, pace: MenuPace) -> FrameReport {
    if level_due(menu, pace) {
        let level = Level::new(screen.level().get().saturating_add(1)).unwrap_or(Level::FULL);
        *screen = ScreenLight::Lit(level);
        if level == Level::FULL {
            menu.phase = MenuPhase::Choosing;
        }
    }
    FrameReport::NOTHING
}

pub fn dim(menu: &mut MenuState, screen: &mut ScreenLight, pace: MenuPace) -> FrameReport {
    if level_due(menu, pace) {
        match screen.level().get().checked_sub(1).and_then(Level::new) {
            Some(level) if level != Level::BLACK => *screen = ScreenLight::Lit(level),
            Some(_) | None => {
                *screen = ScreenLight::Blank(Level::BLACK);
                menu.phase = MenuPhase::Out(WayOut::OptionsBegin);
            }
        }
    }
    FrameReport::NOTHING
}
