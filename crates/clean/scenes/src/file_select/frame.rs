use crate::file_select::phase::{MenuPhase, WayOut};
use crate::file_select::state::{FileSelectStage, FileSelectState, MenuState};
use crate::menu::FrameEnd;
use types::{ControllerButton, Set};

use crate::file_select::fade::MenuFrame;
use crate::file_select::input::SaveMemory;
use crate::file_select::report::{FileSelectReport, UnsupportedWayOut};
use crate::file_select::rules::Rules;
use crate::menu;

impl FileSelectState {
    pub fn frame_end(
        &mut self,
        end: FrameEnd,
        save: SaveMemory,
        &rules: &Rules,
    ) -> Result<Vec<FileSelectReport>, UnsupportedWayOut> {
        let mut playing = *self;
        still_in(playing)?;
        let reports = menu::finished_frames(&end)
            .iter()
            .map(|&pressed| {
                still_in(playing).map(|()| playing.finished_frame(pressed, save, rules))
            })
            .collect::<Result<Vec<FileSelectReport>, UnsupportedWayOut>>()?;
        *self = playing;
        Ok(reports)
    }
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
        save: SaveMemory,
        rules: Rules,
    ) -> FileSelectReport {
        match &mut self.stage {
            FileSelectStage::Loading(step) => {
                let loading = *step;
                self.load_frame(loading, save, rules.menu_pace)
            }
            FileSelectStage::Menu(menu) => {
                let framed = menu.menu_frame(pressed, self.screen, rules);
                self.screen = framed.screen;
                framed.report
            }
        }
    }
}

impl MenuState {
    fn menu_frame(
        &mut self,
        pressed: Set<ControllerButton>,
        screen: render::light::ScreenLight,
        rules: Rules,
    ) -> MenuFrame {
        match self.phase {
            MenuPhase::LoadEnding => MenuFrame {
                report: self.end_load(),
                screen,
            },
            MenuPhase::Brightening => {
                self.fade(screen, rules.menu_brightens(), MenuPhase::Choosing)
            }
            MenuPhase::Choosing => MenuFrame {
                report: self.choose(menu::actions(pressed), rules.helmet_turn),
                screen,
            },
            MenuPhase::Confirming { chosen, turn_left } => MenuFrame {
                report: self.turn(chosen, turn_left, menu::actions(pressed)),
                screen,
            },
            MenuPhase::Leaving => self.fade(
                screen,
                rules.menu_dims(),
                MenuPhase::Out(WayOut::OptionsBegin),
            ),
            MenuPhase::Out(_) => MenuFrame {
                report: FileSelectReport::NOTHING,
                screen,
            },
        }
    }
}
