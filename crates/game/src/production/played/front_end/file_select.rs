//! File select (screens-file-select), from the frame end after the title hands on to it until
//! the options menu begins.

use super::{Fault, FileSelect, Screen, Sound, Stepped, finished};
use screens_file_select::{
    Beginning, FrameEnd, FrameOfWork, FrameReport, Rules, SaveMemory, Unsupported,
};
use types::file_select::FileSelectState;
use types::title::TitleState;
use types::{ControllerButton, Set};

/// A frame end as the title runs: file select's first where the title has handed on to it,
/// none where the title plays it. File select takes one frame of work at a time: a frame end
/// that finished two is asked of the model as a busy one only to learn whether file select
/// begins at it, and is refused if it does.
pub(super) fn begin_after_title(
    title: TitleState,
    work: types::FrameEnd,
    rules: Rules,
    save: &impl SaveMemory,
) -> Result<Option<Stepped>, Fault> {
    let end = frame_end(work);
    let asked = end.unwrap_or(FrameEnd::Busy);
    match (
        screens_file_select::begin_after_title(&title, asked, save, &rules),
        end,
    ) {
        (Beginning::TitleStillOn, _) => Ok(None),
        (Beginning::Begun { .. }, Err(fault)) => Err(fault),
        (Beginning::Begun { state, report }, Ok(_)) => Ok(Some(stepped(
            state,
            &report,
            work,
            FileSelect {
                menu: state,
                frame: FrameOfWork::Ends,
            },
        ))),
    }
}

/// One frame end of file select, its slots asked of save memory's owner.
pub(super) fn step(
    file_select: FileSelect,
    work: types::FrameEnd,
    rules: Rules,
    save: &impl SaveMemory,
) -> Result<Stepped, Fault> {
    let end = frame_end(work)?;
    let mut menu = file_select.menu;
    let report = screens_file_select::frame_end(&mut menu, end, save, &rules)
        .map_err(|Unsupported(way)| Fault::FileSelectLeft(way))?;
    Ok(stepped(menu, &report, work, file_select))
}

/// The frame end as file select reads it.
fn frame_end(work: types::FrameEnd) -> Result<FrameEnd, Fault> {
    match work {
        types::FrameEnd::NoneFinished => Ok(FrameEnd::Busy),
        types::FrameEnd::OneFinished(pressed) => Ok(FrameEnd::Finished(buttons(&pressed))),
        types::FrameEnd::TwoFinished(_) => Err(Fault::TwoFinished),
    }
}

/// The screen after a frame end of file select, which reported `report` and left `menu`, from
/// `before` as it was ahead of it.
fn stepped(
    menu: FileSelectState,
    report: &FrameReport,
    work: types::FrameEnd,
    before: FileSelect,
) -> Stepped {
    let finished = finished(work);
    // A frame of work that went on through the last finished frame end began none at this one,
    // and a frame end with none finished leaves that as it was.
    let (drawn, frame) = match (finished, before.frame) {
        (0, frame) => (0, frame),
        (_, FrameOfWork::GoesOn) => (0, report.frame),
        (_, FrameOfWork::Ends) => (finished, report.frame),
    };
    Stepped {
        screen: Screen::FileSelect(FileSelect { menu, frame }),
        finished,
        drawn,
        sounds: report
            .sounds
            .iter()
            .copied()
            .map(Sound::FileSelect)
            .collect(),
    }
}

/// The pad's buttons just pressed, as file select names them.
fn buttons(pressed: &Set<ControllerButton>) -> Set<screens_file_select::ControllerButton> {
    pressed
        .iter()
        .map(|(button, &down)| (controller_button(button), down))
        .collect()
}

/// The same pad button by file select's name for it.
const fn controller_button(button: ControllerButton) -> screens_file_select::ControllerButton {
    match button {
        ControllerButton::A => screens_file_select::ControllerButton::A,
        ControllerButton::B => screens_file_select::ControllerButton::B,
        ControllerButton::X => screens_file_select::ControllerButton::X,
        ControllerButton::Y => screens_file_select::ControllerButton::Y,
        ControllerButton::L => screens_file_select::ControllerButton::L,
        ControllerButton::R => screens_file_select::ControllerButton::R,
        ControllerButton::Start => screens_file_select::ControllerButton::Start,
        ControllerButton::Select => screens_file_select::ControllerButton::Select,
        ControllerButton::Up => screens_file_select::ControllerButton::Up,
        ControllerButton::Down => screens_file_select::ControllerButton::Down,
        ControllerButton::Left => screens_file_select::ControllerButton::Left,
        ControllerButton::Right => screens_file_select::ControllerButton::Right,
    }
}
