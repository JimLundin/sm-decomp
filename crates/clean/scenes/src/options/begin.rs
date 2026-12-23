use crate::file_select::{FileSelectStage, WayOut};
use crate::menu::FrameEnd;
use crate::options::stage::LoadStep;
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
    if !matches!(file_select.way_out(), Some(WayOut::OptionsBegin)) {
        return MenuBegins::NotYet;
    }
    let FileStart::Starts(settings) = file else {
        return MenuBegins::NoWayToStart;
    };
    let stage = match frame_end {
        FrameEnd::NoneFinished => OptionsState::FIRST_STAGE,
        FrameEnd::OneFinished(_) => load::load(LoadStep::First),
        FrameEnd::TwoFinished(_) => load::load(LoadStep::Second),
    };
    MenuBegins::Begun(OptionsState {
        stage,
        ..OptionsState::begin(settings)
    })
}
