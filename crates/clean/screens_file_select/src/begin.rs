//! Spec: `MenuBegins`. File select begins on the frame end after the title hands on to it, and
//! plays that frame end.

use types::FrameEnd;
use types::file_select::FileSelectState;
use types::title::{TitleStage, TitleState};

use crate::frame;
use crate::input::{self, SaveMemory};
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
        /// What each frame its first frame end finished reports, oldest first.
        reports: Vec<FrameReport>,
    },
}

/// Spec: `MenuBegins`. A frame end that comes as the title runs.
///
/// With the title at `FileSelectBegins`, file select begins loading at step 0 on the title's
/// screen, and plays the same frame end: each frame it finished is one of the load's in turn
/// (`MenuLoads`), and the load takes no way out. In any other stage the title is still on.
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
    let reports = input::finished_frames(&end)
        .iter()
        .map(|&pressed| frame::finished_frame(&mut state, pressed, save, *rules))
        .collect();
    Beginning::Begun { state, reports }
}
