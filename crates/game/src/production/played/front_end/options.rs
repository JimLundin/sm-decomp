//! The options menu (screens-options), from file select's hand-on until it hands on.

use super::{Answers, Fault, FileSelect, Options, Screen, Sound, Stepped, finished};
use crate::production::played::intro;
use screens_options::{FileStart, MenuBegins, NextPiece};
use types::options::{Language, WayOut};

/// A frame end while file select runs: the menu's first, where the model begins it there.
///
/// `None` where the menu doesn't begin, and file select plays the frame end.
pub(super) fn begin(
    file_select: &FileSelect,
    work: types::FrameEnd,
    answers: &impl Answers,
) -> Result<Option<Stepped>, Fault> {
    let file = answers.file();
    let start = file.map_or(FileStart::NoWay, |file| FileStart::Starts(file.settings));
    match screens_options::begin(file_select.menu.stage, start, work) {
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
                sounds: Vec::new(),
            }))
        }
    }
}

/// One frame end of the options menu, each finished frame in turn. Each finished frame of work
/// drew as it began.
///
/// How the chosen file begins is asked of save memory's owner at each frame end.
///
/// Once the menu has handed on to the intro, the next frame end is the hand-on's: the game
/// turns to the intro, whose first frame is the one after (screens-intro `IntroBegins`). A frame
/// end that finished two frames and hands on is refused as `Fault::TwoFinished`, with the State
/// as before it: its second frame is the first of the piece that follows, which no spec states.
pub(super) fn step(
    options: Options,
    work: types::FrameEnd,
    answers: &impl Answers,
) -> Result<Stepped, Fault> {
    let begins = answers.file().ok_or(Fault::FileUnstarted)?.begins;
    let mut menu = options.menu;
    let finished = finished(work);
    let sounds = match screens_options::step(&mut menu, work, begins) {
        Ok(sounds) => sounds,
        Err(NextPiece(_)) if matches!(work, types::FrameEnd::TwoFinished(_)) => {
            return Err(Fault::TwoFinished);
        }
        Err(NextPiece(WayOut::IntroBegins)) => {
            let language = match menu.settings.language {
                Language::English => screens_intro::Language::English,
                Language::Japanese => screens_intro::Language::Japanese,
            };
            let begun = intro::begins(language).map_err(|_| Fault::IntroLanguage)?;
            return Ok(Stepped {
                screen: Screen::Intro(Box::new(super::PlayingIntro::begin(
                    begun,
                    options.actor,
                    menu.settings,
                ))),
                finished,
                drawn: finished,
                sounds: Vec::new(),
            });
        }
        Err(NextPiece(way)) => return Err(Fault::HandedOn(way)),
    };
    Ok(Stepped {
        screen: Screen::Options(Options { menu, ..options }),
        finished,
        drawn: finished,
        sounds: sounds.into_iter().map(Sound::Options).collect(),
    })
}
