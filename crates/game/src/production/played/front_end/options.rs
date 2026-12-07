use super::{Answers, Fault, FileSelect, Options, Screen, Sound, Stepped, finished};
use crate::production::played::intro;
use scenes::options::WayOut;
use scenes::options::{FileStart, MenuBegins, NextPiece};
use session::mode::SceneEnd;

pub(super) fn begin(
    file_select: &FileSelect,
    work: scenes::menu::FrameEnd,
    answers: &impl Answers,
) -> Result<Option<Stepped>, Fault> {
    let file = answers.file();
    let start = file.map_or(FileStart::NoWay, |file| FileStart::Starts(file.settings));
    match scenes::options::begin(file_select.menu.stage, start, work) {
        MenuBegins::NotYet => Ok(None),
        MenuBegins::NoWayToStart => Err(Fault::FileUnstarted),
        MenuBegins::Begun(menu) => {
            let file = file.ok_or(Fault::FileUnstarted)?;
            let finished = finished(work);
            Ok(Some(Stepped {
                screen: Screen::Options(Options {
                    menu,
                    actor: file.actor,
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
    let begins = answers.file().ok_or(Fault::FileUnstarted)?.begins;
    let mut menu = options.menu;
    let finished = finished(work);
    let sounds = match scenes::options::step(&mut menu, work, begins) {
        Ok(sounds) => sounds,
        Err(NextPiece(_)) if matches!(work, scenes::menu::FrameEnd::TwoFinished(_)) => {
            return Err(Fault::TwoFinished);
        }
        Err(NextPiece(WayOut::IntroBegins)) => {
            let begun = intro::begins(menu.settings.language).map_err(|_| Fault::IntroLanguage)?;
            return Ok(Stepped {
                screen: Screen::Intro(Box::new(super::PlayingIntro::begin(
                    begun,
                    options.actor,
                    menu.settings,
                ))),
                finished,
                drawn: finished,
                end: Some(SceneEnd::NewFileReady),
                sounds: Vec::new(),
            });
        }
        Err(NextPiece(way)) => return Err(Fault::HandedOn(way)),
    };
    Ok(Stepped {
        screen: Screen::Options(Options { menu, ..options }),
        finished,
        drawn: finished,
        end: None,
        sounds: sounds.into_iter().map(Sound::Menu).collect(),
    })
}
