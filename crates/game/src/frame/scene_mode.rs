use super::played::{departure, explosion};
use super::{OwnedState, escape_departure};
use crate::state::video::Oam;
use actors::ceres::ElevatorLock;
use render::light::ScreenLight;
use scenes::arrival::state::ArrivalStage;
use scenes::departure::{DepartureScene, LoadAsk, SceneReport, StationStage};
use scenes::explosion::SceneEvent;
use scenes::explosion::state::ExplosionStage;
use scenes::file_select::{FileSelectStage, MenuState};
use scenes::file_select::{MenuPhase, WayOut};
use scenes::flight::FlightReport;
use scenes::intro::state::IntroStage;
use scenes::intro::{Equipment, IntroEvent, IntroReport};
use scenes::title::TitleStage;
use session::modes::{Mode, ModeEnd, next_mode};

pub(super) fn require(active: Mode, end: ModeEnd, incoming: Mode) -> Option<Mode> {
    next_mode(active, Some(end)).filter(|owner| *owner == incoming)
}

pub(super) const fn title_end(stage: TitleStage) -> Option<ModeEnd> {
    if matches!(stage, TitleStage::FileSelectBegins) {
        Some(ModeEnd::FileSelectReady)
    } else {
        None
    }
}

pub(super) const fn file_select_end(stage: FileSelectStage) -> Option<ModeEnd> {
    match stage {
        FileSelectStage::Menu(MenuState {
            phase: MenuPhase::Out(WayOut::OptionsBegin),
            ..
        }) => Some(ModeEnd::OptionsReady),
        FileSelectStage::Menu(_) | FileSelectStage::Loading(_) => None,
    }
}

pub(super) fn intro_end(before: IntroStage, report: Option<&IntroReport>) -> Option<ModeEnd> {
    let report = report?;
    if before != IntroStage::Done
        && report
            .events
            .contains(&IntroEvent::EquipmentSet(Equipment::RETURNED))
    {
        Some(ModeEnd::IntroFinished)
    } else {
        None
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Refused;

pub(super) fn after_flight(report: Option<&FlightReport>) -> Result<Option<ScreenLight>, Refused> {
    let Some(done) = report.filter(|report| report.arrived()) else {
        return Ok(None);
    };
    require(
        Mode::FlightToCeres,
        ModeEnd::CeresFlightFinished,
        Mode::Arrival,
    )
    .map(|_| Some(done.brightness))
    .ok_or(Refused)
}

pub(super) fn arrival_mode(stage: ArrivalStage) -> Result<Option<Mode>, Refused> {
    if matches!(stage, ArrivalStage::Playing) {
        require(Mode::Arrival, ModeEnd::ArrivalFinished, Mode::Rooms)
            .map(Some)
            .ok_or(Refused)
    } else {
        Ok(None)
    }
}

pub(super) fn rooms_mode(lock: Option<ElevatorLock>) -> Option<Mode> {
    let end = lock.map(|_| ModeEnd::ElevatorLocked);
    next_mode(Mode::Rooms, end)
}

pub(super) fn restore_owner(seed: &mut OwnedState) {
    let OwnedState::Escape(state) = seed else {
        return;
    };
    match state.as_mut() {
        escape_departure::State::Departure(run) => run.restore_station_handoff(),
        escape_departure::State::Cinematics(cinematic) => cinematic.run.restore_station_handoff(),
        escape_departure::State::Shaft(_)
        | escape_departure::State::Zebes(_)
        | escape_departure::State::LandingSite(_) => {}
    }
}

pub(super) fn restored_station(
    scene: &departure::Scene,
    phase: DepartureScene,
) -> departure::StationHandoff {
    if matches!(
        (scene, phase),
        (departure::Scene::Station(station), DepartureScene::Station(_))
            if station.scene.stage == ExplosionStage::Complete
    ) {
        departure::StationHandoff::HandedOn
    } else {
        departure::StationHandoff::Waiting
    }
}

pub(super) fn station_work(
    station: &explosion::State,
    handed_on: departure::StationHandoff,
    continuing: impl FnOnce() -> Result<StationStage, departure::Fault>,
) -> Result<SceneReport<player::health::State, Oam>, departure::Fault> {
    if handed_on == departure::StationHandoff::HandedOn {
        Ok(SceneReport::HandedOff(departure::hands_on(station)))
    } else {
        continuing().map(SceneReport::Station)
    }
}

pub(super) fn station_handed_on(output: &explosion::Output) -> departure::StationHandoff {
    let end = if output.events.contains(&SceneEvent::BeginZebesFlight) {
        Some(ModeEnd::ZebesFlightReady)
    } else {
        None
    };
    if next_mode(Mode::Station, end) == Some(Mode::FlightToZebes) {
        departure::StationHandoff::HandedOn
    } else {
        departure::StationHandoff::Waiting
    }
}

pub(super) fn load_ask(landing: Option<scenes::zebes::LandingHandoff>) -> LoadAsk {
    let end = landing.map(|_| ModeEnd::LandingLoadReady);
    if next_mode(Mode::FlightToZebes, end) == Some(Mode::LandingLoad) {
        LoadAsk::Asked
    } else {
        LoadAsk::NotAsked
    }
}
