//! Spec: `MenuBegins`. File select begins on the frame end after the title hands on to it, and
//! plays that frame end.

use types::file_select::{FileSelectState, LoadStep};
use types::title::{TitleStage, TitleState};

use crate::frame;
use crate::input::{FrameEnd, SaveMemory};
use crate::report::FrameReport;
use crate::rules::Rules;

/// What a frame end that comes as the title runs does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Beginning {
    /// The title has not handed on: file select does not begin, and the title plays the frame
    /// end.
    TitleStillOn,
    /// File select began and played the frame end as its first.
    Begun {
        /// File select's State after its first frame end.
        state: FileSelectState,
        /// What its first frame end reports.
        report: FrameReport,
    },
}

/// Spec: `MenuBegins`. A frame end that comes as the title runs.
///
/// With the title at `FileSelectBegins`, file select begins loading at step 0 on the title's
/// screen, and plays the same frame end as the load does (`MenuLoads`). In any other stage the
/// title is still on.
#[must_use]
pub fn begin_after_title(
    title: &TitleState,
    end: FrameEnd,
    save: &impl SaveMemory,
    rules: &Rules,
) -> Beginning {
    if title.stage != TitleStage::FileSelectBegins {
        return Beginning::TitleStillOn;
    }
    let mut state = FileSelectState::begin(title.screen);
    let report = frame::loading_frame(&mut state, LoadStep::Step0, end, save, rules.menu_pace);
    Beginning::Begun { state, report }
}
