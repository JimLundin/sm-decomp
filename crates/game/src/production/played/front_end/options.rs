//! The options menu (screens-options), from file select's hand-on until it hands on.

use super::{Answers, Fault, FileSelect, Options, Screen, Sound, Stepped, finished};
use crate::production::played::intro;
use screens_options::{FileStart, FrameEnd, MenuBegins, NextPiece};
use types::options::{Language, WayOut};
use types::{ControllerButton, Set};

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
    let end = frame_end(work);
    match screens_options::begin(file_select.menu.stage, start, end.unwrap_or(FrameEnd::Busy)) {
        MenuBegins::NotYet => Ok(None),
        MenuBegins::NoWayToStart => Err(Fault::FileUnstarted),
        MenuBegins::Begun(menu) => {
            end?;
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

/// One frame end of the options menu. Each finished frame of work drew as it began.
///
/// How the chosen file begins is asked of save memory's owner at each frame end.
///
/// Once the menu has handed on to the intro, the next frame end is the hand-on's: the game
/// turns to the intro, whose first frame is the one after (screens-intro `IntroBegins`).
pub(super) fn step(
    options: Options,
    work: types::FrameEnd,
    answers: &impl Answers,
) -> Result<Stepped, Fault> {
    let end = frame_end(work)?;
    let begins = answers.file().ok_or(Fault::FileUnstarted)?.begins;
    let mut menu = options.menu;
    let finished = finished(work);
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
fn frame_end(work: types::FrameEnd) -> Result<FrameEnd, Fault> {
    match work {
        types::FrameEnd::NoneFinished => Ok(FrameEnd::Busy),
        types::FrameEnd::OneFinished(pressed) => Ok(FrameEnd::Finished(buttons(&pressed))),
        types::FrameEnd::TwoFinished(_) => Err(Fault::TwoFinished),
    }
}

/// The pad's buttons, each as the model names it.
fn buttons(pressed: &Set<ControllerButton>) -> screens_options::Pressed {
    pressed
        .iter()
        .map(|(pad, &down)| (button(pad), down))
        .collect()
}

/// A pad button in the model's type.
const fn button(pad: ControllerButton) -> screens_options::Button {
    match pad {
        ControllerButton::A => screens_options::Button::A,
        ControllerButton::B => screens_options::Button::B,
        ControllerButton::X => screens_options::Button::X,
        ControllerButton::Y => screens_options::Button::Y,
        ControllerButton::L => screens_options::Button::L,
        ControllerButton::R => screens_options::Button::R,
        ControllerButton::Start => screens_options::Button::Start,
        ControllerButton::Select => screens_options::Button::Select,
        ControllerButton::Up => screens_options::Button::Up,
        ControllerButton::Down => screens_options::Button::Down,
        ControllerButton::Left => screens_options::Button::Left,
        ControllerButton::Right => screens_options::Button::Right,
    }
}
