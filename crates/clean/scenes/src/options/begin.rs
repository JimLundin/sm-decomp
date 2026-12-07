use crate::file_select::{FileSelectStage, MenuState};
use crate::file_select::{MenuPhase, WayOut};
use crate::menu::FrameEnd;
use crate::options::stage::{LoadStep, OptionsStage};
use crate::options::state::OptionsState;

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
