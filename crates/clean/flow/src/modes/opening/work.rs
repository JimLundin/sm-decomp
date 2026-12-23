use scenes::cut::CutEnd;
use scenes::file_select::{self, FileSelectStage, FileSelectState};
use scenes::intro::{CutPermissions, Publication};
use scenes::menu::FrameEnd;
use scenes::options::{OptionsStage, OptionsState};
use scenes::title::{TitleStage, TitleState};
use sound::MusicReply;
use types::{ControllerButton, Set};

use crate::modes::scene::Mode;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpeningRecipient {
    PowerOn,
    Title(TitleStage),
    FileSelect(FileSelectStage),
    Options(OptionsStage),
    Intro(Publication),
    FlightToCeres,
    Outside(Mode),
}

impl OpeningRecipient {
    #[must_use]
    pub const fn from_title(title: TitleState) -> Self {
        match FileSelectState::after_title(title) {
            Some(files) => Self::FileSelect(files.stage),
            None => Self::Title(title.stage),
        }
    }

    #[must_use]
    pub const fn from_file_select(files: FileSelectState) -> Self {
        if matches!(
            files.stage.way_out(),
            Some(file_select::WayOut::OptionsBegin)
        ) {
            Self::Options(OptionsState::FIRST_STAGE)
        } else {
            Self::FileSelect(files.stage)
        }
    }

    #[must_use]
    pub const fn mode(self) -> Mode {
        match self {
            Self::PowerOn => Mode::PowerOn,
            Self::Title(_) => Mode::Title,
            Self::FileSelect(_) => Mode::FileSelect,
            Self::Options(_) => Mode::Options,
            Self::Intro(_) => Mode::Intro,
            Self::FlightToCeres => Mode::FlightToCeres,
            Self::Outside(mode) => mode,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OpeningSceneWork {
    PowerOn(CutEnd),
    Title(FrameEnd),
    FileSelect(Set<ControllerButton>),
    Options(FrameEnd),
    OptionsLoad,
    Intro {
        permissions: CutPermissions,
        music: MusicReply,
    },
    Flight(MusicReply),
}
