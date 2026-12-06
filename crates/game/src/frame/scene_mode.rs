use super::played::{departure, explosion};
use super::{ProductionSeed, escape_departure};
use crate::state::video::Oam;
use game_mode::{ModeKind, SceneEnd, hand_on};
use screens_departure::{DepartureScene, LoadAsk, SceneReport, StationStage};
use screens_explosion::SceneEvent;
use screens_explosion::explosion::ExplosionStage;
use screens_flight::FrameReport;
use screens_intro::intro::IntroStage;
use screens_intro::{Equipment, IntroEvent, Report as IntroReport};
use types::brightness::{Blanking, Brightness};
use types::file_select::{FileSelectStage, MenuPhase, MenuState, WayOut};
use types::light::{Level, ScreenLight};
use types::title::TitleStage;

pub(super) fn require(active: ModeKind, end: SceneEnd, incoming: ModeKind) -> Option<ModeKind> {
    hand_on(active, Some(end)).filter(|owner| *owner == incoming)
}

pub(super) fn title_end(stage: TitleStage) -> Option<SceneEnd> {
    (stage == TitleStage::FileSelectBegins).then_some(SceneEnd::FileSelectReady)
}

pub(super) const fn file_select_end(stage: FileSelectStage) -> Option<SceneEnd> {
    match stage {
        FileSelectStage::Menu(MenuState {
            phase: MenuPhase::Out(WayOut::OptionsBegin),
            ..
        }) => Some(SceneEnd::OptionsReady),
        FileSelectStage::Menu(_) | FileSelectStage::Loading(_) => None,
    }
}

pub(super) fn intro_end(before: IntroStage, report: Option<&IntroReport>) -> Option<SceneEnd> {
    (before != IntroStage::Done
        && report.is_some_and(|report| {
            report
                .events
                .contains(&IntroEvent::EquipmentSet(Equipment::RETURNED))
        }))
    .then_some(SceneEnd::IntroFinished)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Refused;

fn screen_light(brightness: Brightness) -> Option<ScreenLight> {
    let level = Level::new(brightness.level.get())?;
    Some(match brightness.blanking {
        Blanking::Blanked => ScreenLight::Blank(level),
        Blanking::Shown => ScreenLight::Lit(level),
    })
}

pub(super) fn after_flight(report: Option<&FrameReport>) -> Result<Option<ScreenLight>, Refused> {
    let Some(done) = report.filter(|report| report.done) else {
        return Ok(None);
    };
    require(
        ModeKind::FlightToCeres,
        SceneEnd::CeresFlightFinished,
        ModeKind::Arrival,
    )
    .map(|_| screen_light(done.brightness))
    .ok_or(Refused)
}

pub(super) fn arrival_mode(play_begins: bool) -> Result<Option<ModeKind>, Refused> {
    if play_begins {
        require(
            ModeKind::Arrival,
            SceneEnd::ArrivalFinished,
            ModeKind::Rooms,
        )
        .map(Some)
        .ok_or(Refused)
    } else {
        Ok(None)
    }
}

pub(super) const fn rooms_mode(locked: bool) -> Option<ModeKind> {
    let end = if locked {
        Some(SceneEnd::ElevatorLocked)
    } else {
        None
    };
    hand_on(ModeKind::Rooms, end)
}

pub(super) fn restore_owner(seed: &mut ProductionSeed) {
    if let ProductionSeed::Departure(run) = seed {
        run.restore_station_handoff();
    }
    if let ProductionSeed::Escape(state) = seed
        && let escape_departure::State::Cinematics(cinematic) = state.as_mut()
    {
        cinematic.run.restore_station_handoff();
    }
}

pub(super) fn restored_station(scene: &departure::Scene, phase: DepartureScene) -> bool {
    matches!(
        (scene, phase),
        (departure::Scene::Station(station), DepartureScene::Station(_))
            if station.scene.stage == ExplosionStage::Complete
    )
}

pub(super) fn station_work(
    station: &explosion::State,
    handed_on: bool,
    continuing: impl FnOnce() -> Result<StationStage, departure::Fault>,
) -> Result<SceneReport<samus_health::State, Oam>, departure::Fault> {
    if handed_on {
        Ok(SceneReport::HandedOff(departure::hands_on(station)))
    } else {
        continuing().map(SceneReport::Station)
    }
}

pub(super) fn station_handed_on(output: &explosion::Output) -> bool {
    let end = output
        .events
        .contains(&SceneEvent::BeginZebesFlight)
        .then_some(SceneEnd::ZebesFlightReady);
    hand_on(ModeKind::Station, end) == Some(ModeKind::FlightToZebes)
}

pub(super) fn load_ask(landing_requested: bool) -> LoadAsk {
    let end = landing_requested.then_some(SceneEnd::LandingLoadReady);
    if hand_on(ModeKind::FlightToZebes, end) == Some(ModeKind::LandingLoad) {
        LoadAsk::Asked
    } else {
        LoadAsk::NotAsked
    }
}
