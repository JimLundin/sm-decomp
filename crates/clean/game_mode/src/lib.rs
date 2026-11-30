#![cfg(not(doctest))]


/// An owner's turn in an admitted connected running frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunningTurn {
    /// Moves Samus using the carried figure's sprite and appearance cues, without advancing its clip.
    Movement,
    /// Reads the position after her moves, before aiming or fitting the new figure.
    MiniMap,
    /// Uses the carried figure's live clip and consumes the movement events, dash, descent,
    /// vertical speed, and newly selected figure.
    Appearance,
    /// Follows the completed movement result, not the mini-map's earlier position.
    Camera,
}

/// Returns the owner order for a connected running frame. Each owner keeps its own payloads;
/// the caller admits the frame and installs the returned states.
#[must_use]
pub const fn running_frame(early_mini_map: bool) -> &'static [RunningTurn] {
    if early_mini_map {
        &[
            RunningTurn::Movement,
            RunningTurn::MiniMap,
            RunningTurn::Appearance,
            RunningTurn::Camera,
        ]
    } else {
        &[
            RunningTurn::Movement,
            RunningTurn::Appearance,
            RunningTurn::Camera,
        ]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
