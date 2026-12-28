use actors::shaft::rotation::ElevatorLock;
use flow::modes::{HandOn, Mode, ModeEnd, file_start_end, hand_on};
use render::light::ScreenLight;
use scenes::arrival::state::ArrivalStage;
use types::options::FileBegins;

pub(super) fn require(active: Mode, end: ModeEnd, incoming: Mode) -> Option<Mode> {
    hand_on(active, end, ())
        .map(|handoff| handoff.owner)
        .filter(|&owner| owner == incoming)
}

pub(super) fn options_file(
    way: scenes::options::WayOut,
    begins: FileBegins,
    selected: save_files::SavedStart,
    light: ScreenLight,
) -> Result<super::played::front_end::Screen, super::played::front_end::Fault> {
    use super::played::{
        front_end::{Fault, PlayingIntro, Screen},
        intro,
    };

    Ok(if way == scenes::options::WayOut::CeresBegins {
        let pending = scenes::arrival::SavedArrival::released(way, selected, light)
            .map_err(|_| Fault::HandedOn(way))?;
        Screen::SavedArrival(Box::new(pending))
    } else {
        let entry = intro_file(way, begins, selected).ok_or(Fault::HandedOn(way))?;
        let begun = intro::begins(entry.settings.language).map_err(|_| Fault::IntroLanguage)?;
        Screen::Intro(Box::new(PlayingIntro::begin(begun, &entry)))
    })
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

fn intro_file(
    report: scenes::options::WayOut,
    begins: FileBegins,
    selected: save_files::SavedStart,
) -> Option<scenes::intro::HandOn> {
    use scenes::options::WayOut;
    if matches!(report, WayOut::FileSelectAgain | WayOut::ControlsBegin) {
        None
    } else {
        intro_handoff(begins, selected)
    }
}

fn intro_handoff(
    begins: FileBegins,
    selected: save_files::SavedStart,
) -> Option<scenes::intro::HandOn> {
    let end = file_start_end(begins);
    let handoff = hand_on(Mode::Options, end, selected)?;
    if handoff.owner == Mode::Intro {
        let handoff_entry = handoff.entry;
        Some(scenes::intro::HandOn {
            settings: handoff_entry.settings,
            profile: Box::new(handoff_entry.run.profile),
        })
    } else {
        None
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Refused;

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
    lock.and_then(|held| hand_on(Mode::Rooms, ModeEnd::ElevatorLocked, held))
}
