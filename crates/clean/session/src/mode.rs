use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunningTurn {
    Movement,
    MiniMap,
    Appearance,
    Camera,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(from = "bool")]
pub enum EarlyMiniMap {
    Absent,
    Present,
}

impl From<bool> for EarlyMiniMap {
    fn from(present: bool) -> Self {
        if present { Self::Present } else { Self::Absent }
    }
}

#[must_use]
pub const fn running_frame(early_mini_map: EarlyMiniMap) -> &'static [RunningTurn] {
    match early_mini_map {
        EarlyMiniMap::Present => &[
            RunningTurn::Movement,
            RunningTurn::MiniMap,
            RunningTurn::Appearance,
            RunningTurn::Camera,
        ],
        EarlyMiniMap::Absent => &[
            RunningTurn::Movement,
            RunningTurn::Appearance,
            RunningTurn::Camera,
        ],
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ModeKind {
    PowerOn,
    Title,
    FileSelect,
    Options,
    Intro,
    FlightToCeres,
    Arrival,
    Rooms,
    Blackout,
    Station,
    FlightToZebes,
    LandingLoad,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SceneEnd {
    BootSettled,
    FileSelectReady,
    OptionsReady,
    NewFileReady,
    IntroFinished,
    CeresFlightFinished,
    ArrivalFinished,
    ElevatorLocked,
    StationDispatched,
    ZebesFlightReady,
    LandingLoadReady,
}

#[must_use]
pub const fn hand_on(current: ModeKind, report: Option<SceneEnd>) -> Option<ModeKind> {
    match (current, report) {
        (ModeKind::PowerOn, Some(SceneEnd::BootSettled)) => Some(ModeKind::Title),
        (ModeKind::Title, Some(SceneEnd::FileSelectReady)) => Some(ModeKind::FileSelect),
        (ModeKind::FileSelect, Some(SceneEnd::OptionsReady)) => Some(ModeKind::Options),
        (ModeKind::Options, Some(SceneEnd::NewFileReady)) => Some(ModeKind::Intro),
        (ModeKind::Intro, Some(SceneEnd::IntroFinished)) => Some(ModeKind::FlightToCeres),
        (ModeKind::FlightToCeres, Some(SceneEnd::CeresFlightFinished)) => Some(ModeKind::Arrival),
        (ModeKind::Arrival, Some(SceneEnd::ArrivalFinished)) => Some(ModeKind::Rooms),
        (ModeKind::Rooms, Some(SceneEnd::ElevatorLocked)) => Some(ModeKind::Blackout),
        (ModeKind::Blackout, Some(SceneEnd::StationDispatched)) => Some(ModeKind::Station),
        (ModeKind::Station, Some(SceneEnd::ZebesFlightReady)) => Some(ModeKind::FlightToZebes),
        (ModeKind::FlightToZebes, Some(SceneEnd::LandingLoadReady)) => Some(ModeKind::LandingLoad),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkStart {
    Continues,
    Began,
}

impl From<bool> for WorkStart {
    fn from(began: bool) -> Self {
        if began { Self::Began } else { Self::Continues }
    }
}

impl WorkStart {
    #[must_use]
    pub const fn began(self) -> bool {
        matches!(self, Self::Began)
    }
}
