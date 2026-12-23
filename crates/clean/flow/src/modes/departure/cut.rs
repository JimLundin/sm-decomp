use scenes::cut::CutEnd;
pub use scenes::explosion::{StationObservation, StationStage};
use types::NamedStart;

const CARRIED_DESTINATION: NamedStart = NamedStart::LandingSite;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SceneObservation<Health, Sprites> {
    Station(StationObservation<Health, Sprites>),
    Flight,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub enum LoadAsk {
    Asked,
    NotAsked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkDone {
    Unfinished,
    Finished(LoadAsk),
}

impl WorkDone {
    #[must_use]
    pub const fn without_request(end: CutEnd) -> Self {
        match end {
            CutEnd::Finished => Self::Finished(LoadAsk::NotAsked),
            CutEnd::Unfinished => Self::Unfinished,
        }
    }

    #[must_use]
    pub const fn end(self) -> CutEnd {
        match self {
            Self::Finished(_) => CutEnd::Finished,
            Self::Unfinished => CutEnd::Unfinished,
        }
    }

    #[must_use]
    pub const fn load_ask(self) -> LoadAsk {
        match self {
            Self::Finished(ask) => ask,
            Self::Unfinished => LoadAsk::NotAsked,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoaderWork {
    Open,
    Continue,
}

pub(crate) fn is_flight_goal(destination: NamedStart) -> bool {
    destination == CARRIED_DESTINATION
}
