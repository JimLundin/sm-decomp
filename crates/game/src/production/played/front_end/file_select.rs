//! File select (screens-file-select), from the frame end after the title hands on to it until
//! the options menu begins.

use super::{Button, Fault, FileSelect, Pressed, Screen, Sound, Stepped, Work};
use screens_file_select::{
    Beginning, ControllerButton, FrameEnd, FrameOfWork, FrameReport, Rules, SaveMemory, Unsupported,
};
use types::Set;
use types::file_select::{FileSelectStage, FileSelectState, MenuPhase, MenuState};
use types::title::TitleState;

/// A frame end as the title runs: file select's first where the title has handed on to it,
/// none where the title plays it. File select takes one frame of work at a time: a frame end
/// that finished two is asked of the model as a busy one only to learn whether file select
/// begins at it, and is refused if it does.
pub(super) fn begin_after_title(
    title: TitleState,
    work: Work,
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
                chosen: None,
                frame: FrameOfWork::Ends,
            },
        ))),
    }
}

/// One frame end of file select, its slots asked of save memory's owner.
pub(super) fn step(
    file_select: FileSelect,
    work: Work,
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
fn frame_end(work: Work) -> Result<FrameEnd, Fault> {
    match work {
        Work::Unfinished => Ok(FrameEnd::Busy),
        Work::Finished(pressed) => Ok(FrameEnd::Finished(buttons(&pressed))),
        Work::FinishedTwice(_) => Err(Fault::TwoFinished),
    }
}

/// The screen after a frame end of file select, which reported `report` and left `menu`, from
/// `before` as it was ahead of it.
fn stepped(menu: FileSelectState, report: &FrameReport, work: Work, before: FileSelect) -> Stepped {
    let finished = work.finished();
    // A frame of work that went on through the last finished frame end began none at this one,
    // and a frame end with none finished leaves that as it was.
    let (drawn, frame) = match (finished, before.frame) {
        (0, frame) => (0, frame),
        (_, FrameOfWork::GoesOn) => (0, report.frame),
        (_, FrameOfWork::Ends) => (finished, report.frame),
    };
    // The file chosen, which save memory's owner holds once it is chosen; until save-files
    // takes it (`ChoiceRecorded`), the screen carries it on to the options menu.
    let chosen = match menu.stage {
        FileSelectStage::Menu(MenuState {
            phase: MenuPhase::Confirming { chosen, .. },
            ..
        }) => Some(chosen),
        FileSelectStage::Menu(_) | FileSelectStage::Loading(_) => before.chosen,
    };
    Stepped {
        screen: Screen::FileSelect(FileSelect {
            menu,
            chosen,
            frame,
        }),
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
fn buttons(pressed: &Pressed) -> Set<ControllerButton> {
    pressed
        .iter()
        .map(|(button, &down)| (controller_button(button), down))
        .collect()
}

/// The same pad button by file select's name for it.
const fn controller_button(button: Button) -> ControllerButton {
    match button {
        Button::A => ControllerButton::A,
        Button::B => ControllerButton::B,
        Button::X => ControllerButton::X,
        Button::Y => ControllerButton::Y,
        Button::L => ControllerButton::L,
        Button::R => ControllerButton::R,
        Button::Start => ControllerButton::Start,
        Button::Select => ControllerButton::Select,
        Button::Up => ControllerButton::Up,
        Button::Down => ControllerButton::Down,
        Button::Left => ControllerButton::Left,
        Button::Right => ControllerButton::Right,
    }
}
