//! Spec: `OptionsBegins`. The menu begins on the frame end after file select hands on to it.

use types::FrameEnd;
use types::file_select::{FileSelectStage, MenuPhase, MenuState, WayOut};
use types::options::{LoadStep, OptionsStage, OptionsState};

use crate::frame::FileStart;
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
/// begins with the chosen file's settings, and plays the same frame end as its first.
///
/// Each finished frame of it is one load step (`OptionsLoad`), so two finish the load.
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
        // The first finished frame takes the load to step 1; the second plays step 1.
        FrameEnd::TwoFinished(_) => load::load(LoadStep::Second),
    };
    MenuBegins::Begun(state)
}
