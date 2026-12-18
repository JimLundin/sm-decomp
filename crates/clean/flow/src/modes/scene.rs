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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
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
