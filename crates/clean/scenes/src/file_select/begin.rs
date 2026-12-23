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

impl FileSelectState {
    #[must_use]
    pub const fn after_title(title: TitleState) -> Option<Self> {
        if matches!(title.stage, TitleStage::FileSelectBegins) {
            Some(Self::begin(title.screen))
        } else {
            None
        }
    }
}

#[must_use]
pub fn begin_after_title(
    title: &TitleState,
    end: FrameEnd,
    save: &impl SaveMemory,
    rules: &Rules,
) -> Beginning {
    let Some(mut state) = FileSelectState::after_title(*title) else {
        return Beginning::TitleStillOn;
    };
    let reports = menu::finished_frames(&end)
        .iter()
        .map(|&pressed| frame::finished_frame(&mut state, pressed, save, *rules))
        .collect();
    Beginning::Begun { state, reports }
}
