use serde::{Deserialize, Serialize};
use sound::{MusicBank, MusicRequestCheckpoint, MusicRequestState};
use types::options::FileBegins;

use crate::modes::file_start::file_start_end;
use crate::modes::hand_on::hand_on;

use crate::modes::opening::report::OpeningCutRefusal;
use crate::modes::scene::{Mode, ModeEnd};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub enum OpeningMusicPass {
    AwaitingPass,
    Open,
    AwaitingDispatchEnd,
    AwaitingFrameEnd,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OpeningMusicCheckpoint {
    pub pass: OpeningMusicPass,
    pub pending_end: Option<ModeEnd>,
    pub dispatched_file: Option<FileBegins>,
    pub music: MusicRequestCheckpoint,
}

impl OpeningMusicCheckpoint {
    const fn continuation(&self) -> Result<Continuation, OpeningCutRefusal> {
        match (self.pass, self.pending_end, self.dispatched_file) {
            (OpeningMusicPass::AwaitingPass, None, None) => Ok(Continuation::Ready),
            (OpeningMusicPass::Open, None, None) => Ok(Continuation::Open),
            (OpeningMusicPass::AwaitingDispatchEnd, None, Some(file)) => {
                Ok(Continuation::OptionsDispatched(file))
            }
            (OpeningMusicPass::AwaitingFrameEnd, None, None) => Ok(Continuation::WorkEnded),
            (OpeningMusicPass::AwaitingFrameEnd, Some(ModeEnd::IntroFinished), None) => {
                Ok(Continuation::IntroPublished)
            }
            (OpeningMusicPass::AwaitingPass, Some(ModeEnd::CeresFlightFinished), None) => {
                Ok(Continuation::FlightFinished)
            }
            _ => Err(OpeningCutRefusal::InvalidContinuation),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct OpeningMusicState {
    pub(super) continuation: Continuation,
    pub(super) music: MusicRequestState,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SavedOpeningMusic {
    pub(super) continuation: Continuation,
    pub(super) music: MusicRequestCheckpoint,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub(super) enum Continuation {
    Ready,
    Open,
    OptionsDispatched(FileBegins),
    WorkEnded,
    IntroPublished,
    FlightFinished,
}

impl SavedOpeningMusic {
    pub fn restore(self, bank: &MusicBank) -> Result<OpeningMusicState, OpeningCutRefusal> {
        let state = OpeningMusicState {
            continuation: self.continuation,
            music: bank
                .restore(self.music)
                .map_err(|_| OpeningCutRefusal::InvalidContinuation)?,
        };
        state.validate_continuation()?;
        Ok(state)
    }
}

impl OpeningMusicState {
    pub const POWER_ON: Self = Self {
        continuation: Continuation::Ready,
        music: MusicRequestState::POWER_ON,
    };

    pub(super) const fn continue_as(&mut self, continuation: Continuation) {
        self.continuation = continuation;
    }

    pub fn admit(
        checkpoint: OpeningMusicCheckpoint,
        active: Mode,
        bank: &MusicBank,
    ) -> Result<Self, OpeningCutRefusal> {
        let continuation = checkpoint.continuation()?;
        let state = SavedOpeningMusic {
            continuation,
            music: checkpoint.music,
        }
        .restore(bank)?;
        state.validate(active, bank)?;
        Ok(state)
    }

    #[must_use]
    pub const fn music(&self) -> &MusicRequestState {
        &self.music
    }

    #[must_use]
    pub const fn pass(&self) -> OpeningMusicPass {
        match self.continuation {
            Continuation::Ready | Continuation::FlightFinished => OpeningMusicPass::AwaitingPass,
            Continuation::Open => OpeningMusicPass::Open,
            Continuation::OptionsDispatched(_) => OpeningMusicPass::AwaitingDispatchEnd,
            Continuation::WorkEnded | Continuation::IntroPublished => {
                OpeningMusicPass::AwaitingFrameEnd
            }
        }
    }

    #[must_use]
    pub const fn pending_end(&self) -> Option<ModeEnd> {
        match self.continuation {
            Continuation::IntroPublished => Some(ModeEnd::IntroFinished),
            Continuation::FlightFinished => Some(ModeEnd::CeresFlightFinished),
            Continuation::Ready
            | Continuation::Open
            | Continuation::OptionsDispatched(_)
            | Continuation::WorkEnded => None,
        }
    }

    pub fn validate(&self, active: Mode, bank: &MusicBank) -> Result<(), OpeningCutRefusal> {
        self.validate_continuation()?;
        if self.is_continued_by(active) {
            bank.validate_state(&self.music)
                .map_err(|_| OpeningCutRefusal::InvalidContinuation)
        } else {
            Err(OpeningCutRefusal::InvalidContinuation)
        }
    }

    fn is_continued_by(&self, active: Mode) -> bool {
        match self.continuation {
            Continuation::OptionsDispatched(file) => {
                matches!(hand_on(Mode::Options, file_start_end(file), ()), Some(entry) if entry.owner == active)
            }
            Continuation::IntroPublished => active == Mode::Intro,
            Continuation::FlightFinished => active == Mode::FlightToCeres,
            Continuation::WorkEnded => matches!(active, Mode::Intro | Mode::Options),
            Continuation::Open => active.is_opening() && active != Mode::PowerOn,
            Continuation::Ready => true,
        }
    }

    fn validate_continuation(&self) -> Result<(), OpeningCutRefusal> {
        if self.music.set_loading().is_some() && self.continuation != Continuation::Open {
            Err(OpeningCutRefusal::InvalidContinuation)
        } else {
            Ok(())
        }
    }
}
