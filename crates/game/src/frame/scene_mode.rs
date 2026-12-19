use actors::shaft::rotation::ElevatorLock;
use flow::modes::{HandOn, Mode, ModeEnd, file_start_end, hand_on};
use render::light::ScreenLight;
use scenes::arrival::state::ArrivalStage;
use scenes::file_select::{FileSelectStage, MenuState};
use scenes::file_select::{MenuPhase, WayOut};
use scenes::flight::FlightReport;
use scenes::intro::state::IntroStage;
use scenes::intro::{IntroEvent, IntroReport, RETURNED_EQUIPMENT};
use scenes::title::TitleStage;
use types::options::FileBegins;

pub(super) fn require(active: Mode, end: ModeEnd, incoming: Mode) -> Option<Mode> {
    hand_on(active, end, ())
        .map(|handoff| handoff.owner)
        .filter(|owner| *owner == incoming)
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

pub(super) fn options_file(
    way: scenes::options::WayOut,
    begins: FileBegins,
    selected: save_files::SavedStart,
    light: ScreenLight,
) -> Result<(super::played::front_end::Screen, Option<ModeEnd>), super::played::front_end::Fault> {
    use super::played::{
        front_end::{Fault, PlayingIntro, Screen},
        intro,
    };

    if way == scenes::options::WayOut::CeresBegins {
        let pending = scenes::arrival::SavedArrival::released(way, selected, light)
            .map_err(|_| Fault::HandedOn(way))?;
        return Ok((Screen::SavedArrival(Box::new(pending)), None));
    }
    let (end, entry) = intro_file(way, begins, selected).ok_or(Fault::HandedOn(way))?;
    let begun = intro::begins(entry.settings.language).map_err(|_| Fault::IntroLanguage)?;
    Ok((
        Screen::Intro(Box::new(PlayingIntro::begin(begun, &entry))),
        Some(end),
    ))
}

pub(super) const fn options_settings(
    screen: &super::played::front_end::Screen,
) -> Option<types::options::Settings> {
    use super::played::front_end::Screen;
    match screen {
        Screen::Options(options) => Some(options.menu.settings),
        Screen::Intro(intro) => Some(intro.actors.entry.settings),
        Screen::SavedArrival(pending) => Some(pending.start.settings),
        Screen::Title(_) | Screen::FileSelect(_) => None,
    }
}

pub(super) fn intro_file(
    report: scenes::options::WayOut,
    begins: FileBegins,
    selected: save_files::SavedStart,
) -> Option<(ModeEnd, scenes::intro::HandOn)> {
    use scenes::options::WayOut;
    if matches!(report, WayOut::FileSelectAgain | WayOut::ControlsBegin) {
        return None;
    }
    let end = file_start_end(begins);
    let handoff = hand_on(Mode::Options, end, selected)?;
    if handoff.owner != Mode::Intro {
        return None;
    }
    let selected = handoff.entry;
    Some((
        end,
        scenes::intro::HandOn {
            settings: selected.settings,
            profile: Box::new(selected.run.profile),
        },
    ))
}

pub(super) fn intro_end(before: IntroStage, report: Option<&IntroReport>) -> Option<ModeEnd> {
    let report = report?;
    if before != IntroStage::Done
        && report
            .events
            .contains(&IntroEvent::EquipmentSet(RETURNED_EQUIPMENT))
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
    hand_on(
        Mode::FlightToCeres,
        ModeEnd::CeresFlightFinished,
        scenes::arrival::HandOn {
            light: done.brightness,
        },
    )
    .map(|handoff| Some(handoff.entry.light))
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

pub(super) fn rooms_handoff(lock: Option<ElevatorLock>) -> Option<HandOn<ElevatorLock>> {
    lock.and_then(|lock| hand_on(Mode::Rooms, ModeEnd::ElevatorLocked, lock))
}
