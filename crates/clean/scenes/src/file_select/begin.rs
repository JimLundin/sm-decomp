use crate::file_select::state::FileSelectState;
use crate::menu::FrameEnd;
use crate::title::{TitleStage, TitleState};

use crate::file_select::frame;
use crate::file_select::input::SaveMemory;
use crate::file_select::report::FileSelectReport;
use crate::file_select::rules::Rules;
use crate::menu;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Beginning {
    TitleStillOn,
    Begun {
        state: FileSelectState,
        reports: Vec<FileSelectReport>,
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
    let reports = menu::finished_frames(&end)
        .iter()
        .map(|&pressed| frame::finished_frame(&mut state, pressed, save, *rules))
        .collect();
    Beginning::Begun { state, reports }
}
