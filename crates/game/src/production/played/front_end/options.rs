//! The options menu (screens-options), from file select's hand-on until it hands on.

use super::{Answers, Button, Fault, FileSelect, Options, Pressed, Screen, Sound, Stepped, Work};
use crate::production::played::intro;
use screens_options::{FileStart, FrameEnd, MenuBegins, NextPiece};
use types::options::{Language, WayOut};

/// A frame end while file select runs: the menu's first, where the model begins it there.
///
/// `None` where the menu doesn't begin, and file select plays the frame end.
pub(super) fn begin(
    file_select: &FileSelect,
    work: Work,
    answers: &impl Answers,
) -> Result<Option<Stepped>, Fault> {
    let file = file_select
        .chosen
        .and_then(|slot| answers.file(slot).map(|file| (slot, file)));
    let start = file.map_or(FileStart::NoWay, |(_, file)| {
        FileStart::Starts(file.settings)
    });
    let end = frame_end(work);
    match screens_options::begin(file_select.menu.stage, start, end.unwrap_or(FrameEnd::Busy)) {
        MenuBegins::NotYet => Ok(None),
        MenuBegins::NoWayToStart => Err(Fault::FileUnstarted),
        MenuBegins::Begun(menu) => {
            end?;
            let (chosen, file) = file.ok_or(Fault::FileUnstarted)?;
            let finished = work.finished();
            Ok(Some(Stepped {
                screen: Screen::Options(Options {
                    menu,
                    chosen,
                    actor: file.actor,
                }),
                finished,
                drawn: finished,
                sounds: Vec::new(),
            }))
        }
    }
}

/// One frame end of the options menu. Each finished frame of work drew as it began.
///
/// How the chosen file begins is asked of save memory's owner at each frame end.
///
/// Once the menu has handed on to the intro, the next frame end is the hand-on's: the game
/// turns to the intro, whose first frame is the one after (screens-intro `IntroBegins`).
pub(super) fn step(options: Options, work: Work, answers: &impl Answers) -> Result<Stepped, Fault> {
    let end = frame_end(work)?;
    let begins = answers
        .file(options.chosen)
        .ok_or(Fault::FileUnstarted)?
        .begins;
    let mut menu = options.menu;
    let finished = work.finished();
    let sounds = match screens_options::step(&mut menu, end, begins) {
        Ok(sounds) => sounds,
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

/// The model's frame end: the buttons just pressed as the one finished frame began.
fn frame_end(work: Work) -> Result<FrameEnd, Fault> {
    match work {
        Work::Unfinished => Ok(FrameEnd::Busy),
        Work::Finished(pressed) => Ok(FrameEnd::Finished(buttons(&pressed))),
        Work::FinishedTwice(_) => Err(Fault::TwoFinished),
    }
}

/// The pad's buttons, each as the model names it.
fn buttons(pressed: &Pressed) -> screens_options::Pressed {
    pressed
        .iter()
        .map(|(pad, &down)| (button(pad), down))
        .collect()
}

/// A pad button in the model's type.
const fn button(pad: Button) -> screens_options::Button {
    match pad {
        Button::A => screens_options::Button::A,
        Button::B => screens_options::Button::B,
        Button::X => screens_options::Button::X,
        Button::Y => screens_options::Button::Y,
        Button::L => screens_options::Button::L,
        Button::R => screens_options::Button::R,
        Button::Start => screens_options::Button::Start,
        Button::Select => screens_options::Button::Select,
        Button::Up => screens_options::Button::Up,
        Button::Down => screens_options::Button::Down,
        Button::Left => screens_options::Button::Left,
        Button::Right => screens_options::Button::Right,
    }
}
