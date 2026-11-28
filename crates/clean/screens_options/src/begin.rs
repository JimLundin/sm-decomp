//! Spec: `OptionsBegins`. The menu begins on the frame end after file select hands on to it.

use types::file_select::{FileSelectStage, MenuPhase, MenuState, WayOut};
use types::options::{LoadStep, OptionsState};

use crate::frame::{FileStart, FrameEnd};
use crate::load;

/// Spec: `OptionsBegins`. What a frame end does while file select runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuBegins {
    /// The menu began, and played the frame end as its first: the State after it.
    Begun(OptionsState),
    /// File select hasn't handed on: the menu doesn't begin, and file select plays the frame end.
    NotYet,
    /// Save memory's owner has no way to start the chosen file: the run refuses the frame end as
    /// Unsupported.
    NoWayToStart,
}

/// Spec: `OptionsBegins`. With file select at `OptionsBegin` as the frame end comes, the menu
/// begins with the chosen file's settings, and the same frame end plays as its first load step.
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
    if let FrameEnd::Finished(_) = frame_end {
        state.stage = load::load(LoadStep::First);
    }
    MenuBegins::Begun(state)
}
