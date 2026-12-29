use crate::file_select::phase::{MenuPhase, WayOut};
use crate::file_select::state::{FileSelectStage, FileSelectState, MenuState};
use crate::menu::FrameEnd;
use types::{ControllerButton, Set};

use crate::file_select::input::SaveMemory;
use crate::file_select::report::{FileSelectReport, UnsupportedWayOut};
use crate::file_select::rules::Rules;
use crate::menu;

pub fn frame_end(
    state: &mut FileSelectState,
    end: FrameEnd,
    save: &impl SaveMemory,
    &rules: &Rules,
) -> Result<Vec<FileSelectReport>, UnsupportedWayOut> {
    let mut playing = *state;
    still_in(playing)?;
    let reports = menu::finished_frames(&end)
        .iter()
        .map(|&pressed| still_in(playing).map(|()| playing.finished_frame(pressed, save, rules)))
        .collect::<Result<Vec<FileSelectReport>, UnsupportedWayOut>>()?;
    *state = playing;
    Ok(reports)
}

const fn still_in(state: FileSelectState) -> Result<(), UnsupportedWayOut> {
    match state.stage.way_out() {
        Some(way) => Err(UnsupportedWayOut(way)),
        None => Ok(()),
    }
}

impl FileSelectState {
    pub(crate) fn finished_frame(
        &mut self,
        pressed: Set<ControllerButton>,
        save: &impl SaveMemory,
        rules: Rules,
    ) -> FileSelectReport {
        match self.stage {
            FileSelectStage::Loading(step) => self.load_frame(step, save, rules.menu_pace),
            FileSelectStage::Menu(ref mut menu) => {
                menu.menu_frame(pressed, &mut self.screen, rules)
            }
        }
    }
}

impl MenuState {
    fn menu_frame(
        &mut self,
        pressed: Set<ControllerButton>,
        screen: &mut render::light::ScreenLight,
        rules: Rules,
    ) -> FileSelectReport {
        match self.phase {
            MenuPhase::LoadEnding => self.end_load(),
            MenuPhase::Brightening => {
                self.fade(screen, rules.menu_brightens(), MenuPhase::Choosing)
            }
            MenuPhase::Choosing => self.choose(menu::actions(pressed), rules.helmet_turn),
            MenuPhase::Confirming { chosen, turn_left } => {
                self.turn(chosen, turn_left, menu::actions(pressed))
            }
            MenuPhase::Leaving => self.fade(
                screen,
                rules.menu_dims(),
                MenuPhase::Out(WayOut::OptionsBegin),
            ),
            MenuPhase::Out(_) => FileSelectReport::NOTHING,
        }
    }
}
