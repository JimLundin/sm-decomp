use serde::{Deserialize, Serialize};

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

impl Mode {
    pub(super) const fn is_opening(self) -> bool {
        matches!(
            self,
            Self::PowerOn
                | Self::Title
                | Self::FileSelect
                | Self::Options
                | Self::Intro
                | Self::FlightToCeres
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ModeEnd {
    BootSettled,
    FileSelectReady,
    OptionsReady,
    NewFileReady,
    SavedEscapeReady,
    SavedArrivalReady,
    SavedRoomReady,
    IntroFinished,
    CeresFlightFinished,
    ArrivalFinished,
    ElevatorLocked,
    StationDispatched,
    ZebesFlightReady,
    LandingLoadReady,
}
