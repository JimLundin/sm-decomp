use crate::file_select::phase::{MenuPhase, WayOut};
use crate::file_select::state::{FileSelectStage, FileSelectState};
use crate::menu::FrameEnd;
use types::{ControllerButton, Set};

use crate::file_select::input::SaveMemory;
use crate::file_select::report::{FileSelectReport, UnsupportedWayOut};
use crate::file_select::rules::Rules;
use crate::file_select::{choosing, confirming, fade, load};
use crate::menu;

pub fn frame_end(
    state: &mut FileSelectState,
    end: FrameEnd,
    save: &impl SaveMemory,
    rules: &Rules,
) -> Result<Vec<FileSelectReport>, UnsupportedWayOut> {
    still_in(*state)?;
    let mut playing = *state;
    let mut reports = Vec::new();
    for &pressed in menu::finished_frames(&end) {
        still_in(playing)?;
        reports.push(finished_frame(&mut playing, pressed, save, *rules));
    }
    *state = playing;
    Ok(reports)
}

const fn still_in(state: FileSelectState) -> Result<(), UnsupportedWayOut> {
    match state.stage {
        FileSelectStage::Menu(menu) => match menu.phase {
            MenuPhase::Out(way) => Err(UnsupportedWayOut(way)),
            MenuPhase::LoadEnding
            | MenuPhase::Brightening
            | MenuPhase::Choosing
            | MenuPhase::Confirming { .. }
            | MenuPhase::Leaving => Ok(()),
        },
        FileSelectStage::Loading(_) => Ok(()),
    }
}

pub fn finished_frame(
    state: &mut FileSelectState,
    pressed: Set<ControllerButton>,
    save: &impl SaveMemory,
    rules: Rules,
) -> FileSelectReport {
    let menu = match state.stage {
        FileSelectStage::Loading(step) => {
            let (next_stage, report) =
                load::load_frame(step, &mut state.screen, save, rules.menu_pace);
            state.stage = next_stage;
            return report;
        }
        FileSelectStage::Menu(ref mut menu) => menu,
    };
    match menu.phase {
        MenuPhase::LoadEnding => load::end_load(menu),
        MenuPhase::Brightening => fade::frame(
            menu,
            &mut state.screen,
            rules.menu_brightens(),
            MenuPhase::Choosing,
        ),
        MenuPhase::Choosing => choosing::choose(menu, menu::actions(pressed), rules.helmet_turn),
        MenuPhase::Confirming { chosen, turn_left } => {
            confirming::turn(menu, chosen, turn_left, menu::actions(pressed))
        }
        MenuPhase::Leaving => fade::frame(
            menu,
            &mut state.screen,
            rules.menu_dims(),
            MenuPhase::Out(WayOut::OptionsBegin),
        ),
        MenuPhase::Out(_) => FileSelectReport::NOTHING,
    }
}
