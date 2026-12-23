use crate::options::stage::{OptionsStage, WayOut};
use crate::options::state::OptionsState;
use render::light::Progress;
use types::options::FileBegins;

use crate::options::fade;

pub(crate) const fn darken(state: OptionsState, way_out: WayOut) -> OptionsState {
    let faded = fade::frame(state.screen, fade::DARKENS);
    OptionsState {
        screen: faded.light,
        stage: match faded.progress {
            Progress::Going => state.stage,
            Progress::Done => OptionsStage::HandedOn(way_out),
        },
        ..state
    }
}

pub(crate) const fn into_game(begins: FileBegins) -> WayOut {
    match begins {
        FileBegins::Intro => WayOut::IntroBegins,
        FileBegins::Escape => WayOut::EscapeBegins,
        FileBegins::CeresArrival => WayOut::CeresBegins,
        FileBegins::InPlay => WayOut::PlayContinues,
    }
}

impl WayOut {
    #[must_use]
    pub const fn file_begins(self) -> Option<FileBegins> {
        match self {
            Self::IntroBegins => Some(FileBegins::Intro),
            Self::EscapeBegins => Some(FileBegins::Escape),
            Self::CeresBegins => Some(FileBegins::CeresArrival),
            Self::PlayContinues => Some(FileBegins::InPlay),
            Self::FileSelectAgain | Self::ControlsBegin => None,
        }
    }
}
