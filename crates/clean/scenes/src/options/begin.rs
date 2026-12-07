use types::FrameEnd;
use types::file_select::{FileSelectStage, MenuPhase, MenuState, WayOut};
use types::options::{LoadStep, OptionsStage, OptionsState};

use crate::options::frame::FileStart;
use crate::options::load;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuBegins {
    Begun(OptionsState),
    NotYet,
    NoWayToStart,
}

#[must_use]
pub const fn begin(
    file_select: FileSelectStage,
    file: FileStart,
    frame_end: FrameEnd,
) -> MenuBegins {
    let FileSelectStage::Menu(MenuState {
        phase: MenuPhase::Out(WayOut::OptionsBegin),
        ..
    }) = file_select
    else {
        return MenuBegins::NotYet;
    };
    let FileStart::Starts(settings) = file else {
        return MenuBegins::NoWayToStart;
    };
    let mut state = OptionsState::begin(settings);
    state.stage = match frame_end {
        FrameEnd::NoneFinished => OptionsStage::Loading(LoadStep::First),
        FrameEnd::OneFinished(_) => load::load(LoadStep::First),
        FrameEnd::TwoFinished(_) => load::load(LoadStep::Second),
    };
    MenuBegins::Begun(state)
}
