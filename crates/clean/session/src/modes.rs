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
pub enum Mode {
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
pub enum ModeEnd {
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
pub const fn next_mode(current: Mode, report: Option<ModeEnd>) -> Option<Mode> {
    match (current, report) {
        (Mode::PowerOn, Some(ModeEnd::BootSettled)) => Some(Mode::Title),
        (Mode::Title, Some(ModeEnd::FileSelectReady)) => Some(Mode::FileSelect),
        (Mode::FileSelect, Some(ModeEnd::OptionsReady)) => Some(Mode::Options),
        (Mode::Options, Some(ModeEnd::NewFileReady)) => Some(Mode::Intro),
        (Mode::Intro, Some(ModeEnd::IntroFinished)) => Some(Mode::FlightToCeres),
        (Mode::FlightToCeres, Some(ModeEnd::CeresFlightFinished)) => Some(Mode::Arrival),
        (Mode::Arrival, Some(ModeEnd::ArrivalFinished)) => Some(Mode::Rooms),
        (Mode::Rooms, Some(ModeEnd::ElevatorLocked)) => Some(Mode::Blackout),
        (Mode::Blackout, Some(ModeEnd::StationDispatched)) => Some(Mode::Station),
        (Mode::Station, Some(ModeEnd::ZebesFlightReady)) => Some(Mode::FlightToZebes),
        (Mode::FlightToZebes, Some(ModeEnd::LandingLoadReady)) => Some(Mode::LandingLoad),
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
