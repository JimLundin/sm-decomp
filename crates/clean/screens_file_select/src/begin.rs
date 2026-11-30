use types::FrameEnd;
use types::file_select::FileSelectState;
use types::title::{TitleStage, TitleState};

use crate::frame;
use crate::input::{self, SaveMemory};
use crate::report::FrameReport;
use crate::rules::Rules;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Beginning {
    TitleStillOn,
    Begun {
        state: FileSelectState,
        reports: Vec<FrameReport>,
    },
}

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
