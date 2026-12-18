use super::{Answers, Fault, FileSelect, Options, Screen, Sound, Stepped, finished};
use crate::production::scene_mode;
use scenes::options::{FileStart, MenuBegins, NextPiece};

pub(super) fn begin(
    file_select: &FileSelect,
    work: scenes::menu::FrameEnd,
    answers: &impl Answers,
) -> Result<Option<Stepped>, Fault> {
    let file = answers.file();
    let start = file.as_ref().map(|file| file.entry.file);
    match scenes::options::begin(
        file_select.menu.stage,
        start.unwrap_or(FileStart::NoWay),
        work,
    ) {
        MenuBegins::NotYet => Ok(None),
        MenuBegins::NoWayToStart => Err(Fault::FileUnstarted),
        MenuBegins::Begun(menu) => {
            let selected = file.ok_or(Fault::FileUnstarted)?;
            let finished = finished(work);
            Ok(Some(Stepped {
                discovery: None,
                screen: Screen::Options(Options { menu, selected }),
                finished,
                drawn: finished,
                end: None,
                sounds: Vec::new(),
            }))
        }
    }
}

pub(super) fn step(options: Options, work: scenes::menu::FrameEnd) -> Result<Stepped, Fault> {
    let begins = options.selected.begins;
    let mut menu = options.menu;
    let finished = finished(work);
    let sounds = match scenes::options::step(&mut menu, work, begins) {
        Ok(sounds) => sounds,
        Err(NextPiece(_)) if matches!(work, scenes::menu::FrameEnd::TwoFinished(_)) => {
            return Err(Fault::TwoFinished);
        }
        Err(NextPiece(way)) => {
            let selected = ::save_files::SavedStart {
                settings: menu.settings,
                run: options.selected.entry.run,
            };
            let (screen, end) = scene_mode::options_file(way, begins, selected, menu.screen)?;
            return Ok(Stepped {
<<<<<<< HEAD
                discovery: None,
                screen: Screen::Intro(Box::new(super::PlayingIntro::begin(begun, &entry))),
=======
                screen,
>>>>>>> 51b72615d4 (Arrival: receive a saved Ceres file through ordinary production [exact])
                finished,
                drawn: finished,
                end,
                sounds: Vec::new(),
            });
        }
    };
    Ok(Stepped {
        discovery: None,
        screen: Screen::Options(Options { menu, ..options }),
        finished,
        drawn: finished,
        end: None,
        sounds: sounds.into_iter().map(Sound::Menu).collect(),
    })
}
