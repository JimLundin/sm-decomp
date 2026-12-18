use rooms::NamedStart;
use scenes::cut::CutEnd;
use scenes::zebes::HandOn;

const CARRIED_DESTINATION: NamedStart = NamedStart::LandingSite;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StationStage {
    Dark,
    Setup,
    Running,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StationObservation<Health, Sprites> {
    Stage(StationStage),
    HandOnPending(HandOn<Health, Sprites>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SceneObservation<Health, Sprites> {
    Station(StationObservation<Health, Sprites>),
    Flight,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

pub fn flight_carries(destination: NamedStart) -> bool {
    destination == CARRIED_DESTINATION
}
