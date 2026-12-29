use scenes::file_select::{self, FileSelectReport};
use scenes::flight::{Completion, FlightReport};
use scenes::intro::state::IntroStage;
use scenes::intro::{IntroCutEvent, Publication};
use scenes::options::{self, LoadWorkEnd, NextPiece};
use scenes::title::TitleReport;
use sound::{
    MusicEffects, MusicOfferError, MusicOfferResult, MusicReply, MusicRequest, MusicSelection,
    MusicSet,
};

use crate::modes::hand_on::HandOn;
use crate::modes::intro_cut::UnsupportedCutCoverage;
use crate::modes::scene::{Mode, ModeEnd};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpeningCutReport {
    pub active: Mode,
    pub reply: MusicReply,
    pub events: Vec<OpeningEvent>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OpeningEvent {
    Work(Mode),
    Service(Option<MusicSelection>),
    LoadReturned(MusicSet),
    Sample(Mode, MusicReply),
    Offer {
        request: MusicRequest,
        result: MusicOfferResult,
    },
    Effects(MusicEffects),
    Admitted(HandOn<()>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpeningCutRefusal {
    TimingCoverage,
    IntroCoverage(UnsupportedCutCoverage),
    SceneWayOut,
    UnscheduledWayOut,
    InvalidContinuation,
    WrongReport,
    MusicOffer(MusicOfferError),
}

impl From<UnsupportedCutCoverage> for OpeningCutRefusal {
    fn from(coverage: UnsupportedCutCoverage) -> Self {
        Self::IntroCoverage(coverage)
    }
}

impl From<MusicOfferError> for OpeningCutRefusal {
    fn from(error: MusicOfferError) -> Self {
        Self::MusicOffer(error)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpeningCutFailure<E> {
    Scene(E),
    Opening(OpeningCutRefusal),
}

impl OpeningCutFailure<OpeningCutRefusal> {
    #[must_use]
    pub const fn refusal(self) -> OpeningCutRefusal {
        match self {
            Self::Scene(reason) | Self::Opening(reason) => reason,
        }
    }
}

impl<E> From<OpeningCutRefusal> for OpeningCutFailure<E> {
    fn from(refusal: OpeningCutRefusal) -> Self {
        Self::Opening(refusal)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BootProgress {
    Running,
    Settled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OptionsWork {
    Stepped(Option<options::WayOut>),
    Dispatched(NextPiece),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OpeningWorkReport {
    PowerOn(BootProgress),
    Title(TitleReport),
    FileSelect {
        report: FileSelectReport,
        way_out: Option<file_select::WayOut>,
    },
    Options(OptionsWork),
    OptionsLoad(LoadWorkEnd),
    Intro(IntroOpeningReport),
    Flight {
        completion: Completion,
        sample: Option<MusicReply>,
        offers: Vec<MusicRequest>,
    },
}

impl OpeningWorkReport {
    #[must_use]
    pub fn from_flight(report: &FlightReport) -> Self {
        Self::Flight {
            completion: report.completion,
            sample: report.music_sample.clone(),
            offers: report.music.clone(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub enum IntroCompletion {
    Pending,
    Completed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IntroOpeningReport {
    pub completed: IntroCompletion,
    pub publication: Publication,
    pub end: Option<ModeEnd>,
    pub sample: Option<MusicReply>,
    pub offers: Vec<MusicRequest>,
}

impl IntroOpeningReport {
    #[must_use]
    pub fn from_events<Picture>(
        events: &[IntroCutEvent<Picture>],
        publication: Publication,
    ) -> Self {
        events.iter().fold(
            Self {
                completed: IntroCompletion::Pending,
                publication,
                end: None,
                sample: None,
                offers: Vec::new(),
            },
            Self::recorded,
        )
    }

    pub(super) const fn checked_end(&self) -> Result<Option<ModeEnd>, OpeningCutRefusal> {
        match (self.end, self.publication) {
            (None, _) => Ok(None),
            (end @ Some(ModeEnd::IntroFinished), Publication::Published) => Ok(end),
            _ => Err(OpeningCutRefusal::WrongReport),
        }
    }

    fn recorded<Picture>(self, event: &IntroCutEvent<Picture>) -> Self {
        match event {
            IntroCutEvent::Sampled { music, .. } => Self {
                sample: Some(music.clone()),
                ..self
            },
            IntroCutEvent::WorkCompleted => Self {
                completed: IntroCompletion::Completed,
                ..self
            },
            IntroCutEvent::Music(request) => Self {
                offers: self.offers.into_iter().chain([request.clone()]).collect(),
                ..self
            },
            IntroCutEvent::Published(frame) => Self {
                publication: Publication::Published,
                end: intro_end(frame.scene.stage),
                ..self
            },
            IntroCutEvent::DrawAsked
            | IntroCutEvent::Scene(_)
            | IntroCutEvent::Installed(_)
            | IntroCutEvent::InstallationRefused(_)
            | IntroCutEvent::RoomRefused(_)
            | IntroCutEvent::RoomTurned(_)
            | IntroCutEvent::RoomSound(_) => self,
        }
    }
}

const fn intro_end(stage: IntroStage) -> Option<ModeEnd> {
    if matches!(stage, IntroStage::Done) {
        Some(ModeEnd::IntroFinished)
    } else {
        None
    }
}
