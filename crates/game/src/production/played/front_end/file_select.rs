use super::{Fault, FileSelect, Screen, Sound, Stepped};
use crate::production::scene_mode;
use scenes::file_select::FileSelectState;
use scenes::file_select::{
    Beginning, FileSelectReport, FrameOfWork, Rules, SaveMemory, UnsupportedWayOut,
};
use scenes::title::TitleState;

pub(super) fn begin_after_title(
    title: TitleState,
    work: scenes::menu::FrameEnd,
    rules: Rules,
    save: &impl SaveMemory,
) -> Option<Stepped> {
    match scenes::file_select::begin_after_title(&title, work, save, &rules) {
        Beginning::TitleStillOn => None,
        Beginning::Begun { state, reports } => Some(stepped(state, &reports, FrameOfWork::Ends)),
    }
}

pub(super) fn step(
    file_select: FileSelect,
    work: scenes::menu::FrameEnd,
    rules: Rules,
    save: &impl SaveMemory,
) -> Result<Stepped, Fault> {
    let mut menu = file_select.menu;
    let reports = scenes::file_select::frame_end(&mut menu, work, save, &rules)
        .map_err(|UnsupportedWayOut(way)| Fault::FileSelectLeft(way))?;
    Ok(stepped(menu, &reports, file_select.frame))
}

fn stepped(menu: FileSelectState, reports: &[FileSelectReport], before: FrameOfWork) -> Stepped {
    let mut frame = before;
    let mut finished: u16 = 0;
    let mut drawn: u16 = 0;
    for report in reports {
        finished = finished.wrapping_add(1);
        if frame == FrameOfWork::Ends {
            drawn = drawn.wrapping_add(1);
        }
        frame = report.frame;
    }
    Stepped {
        intro_picture: None,
        discovery: None,
        screen: Screen::FileSelect(FileSelect { menu, frame }),
        finished,
        drawn,
        end: scene_mode::file_select_end(menu.stage),
        sounds: reports
            .iter()
            .flat_map(|report| report.sounds.iter().copied())
            .map(Sound::Menu)
            .collect(),
    }
}
