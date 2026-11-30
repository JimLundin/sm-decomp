#![cfg(not(doctest))]
//! Selects the next scene on the new-file journey.

/// The scene that owns the work, held by the caller.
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

/// A report from a scene at its hand-on point.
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

/// Selects the incoming owner for work after the report.
///
/// With no report, or with one that belongs to a different scene, returns `None`
/// so the caller keeps the current owner.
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
