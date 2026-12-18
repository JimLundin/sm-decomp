use super::{Answers, Fault, FileSelect, Options, Screen, Sound, Stepped, finished};
use crate::production::played::intro;
use crate::production::scene_mode;
use scenes::options::{FileStart, MenuBegins, NextPiece};

pub(super) fn begin(
    file_select: &FileSelect,
    work: scenes::menu::FrameEnd,
    answers: &impl Answers,
) -> Result<Option<Stepped>, Fault> {
    let file = answers.file();
    let start = FileStart::of(file.as_ref().map(|file| file.run.profile.settings));
    match scenes::options::begin(file_select.menu.stage, start, work) {
        MenuBegins::NotYet => Ok(None),
        MenuBegins::NoWayToStart => Err(Fault::FileUnstarted),
        MenuBegins::Begun(menu) => {
            let entry = scenes::options::HandOn {
                file: start,
                run: file.ok_or(Fault::FileUnstarted)?.run,
            };
            let finished = finished(work);
            Ok(Some(Stepped {
                screen: Screen::Options(Options {
                    menu,
                    run: entry.run,
                }),
                finished,
                drawn: finished,
                end: None,
                sounds: Vec::new(),
            }))
        }
    }
}

pub(super) fn step(
    options: Options,
    work: scenes::menu::FrameEnd,
    answers: &impl Answers,
) -> Result<Stepped, Fault> {
    let begins = answers.file_begins().ok_or(Fault::FileUnstarted)?;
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
                run: options.run,
            };
            let (end, entry) = scene_mode::intro_file(way, selected).ok_or(Fault::HandedOn(way))?;
            let begun = intro::begins(entry.settings.language).map_err(|_| Fault::IntroLanguage)?;
            return Ok(Stepped {
                screen: Screen::Intro(Box::new(super::PlayingIntro::begin(begun, entry))),
                finished,
                drawn: finished,
                end: Some(end),
                sounds: Vec::new(),
            });
        }
    };
    Ok(Stepped {
        screen: Screen::Options(Options { menu, ..options }),
        finished,
        drawn: finished,
        end: None,
        sounds: sounds.into_iter().map(Sound::Menu).collect(),
    })
}
