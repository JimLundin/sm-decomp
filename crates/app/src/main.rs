//! The application: a new game played live in an X11 window, the keyboard its pad.
//!
//! `super-metroid ceres` starts a new game at the Ceres arrival. The ROM is `SM_ROM`, else
//! `rom/sm.smc`. Each frame drains the keyboard's events, plays one frame with the pad's held
//! buttons, encodes the game's video for the line compositor and shows the picture. Frames
//! keep to the console's 60.0988 a second, with no catch-up after a late one. On a fault the
//! last picture stays up and the title names it.
//!
//! With `SM_SMOKE` naming a file, the window is a smoke run's: it publishes its count of
//! presented frames, holds before each frame past the one its driver lets it run to, and at
//! the driver's stop writes the last picture's pixels to that file and exits, failing if a
//! frame faulted.

use std::io::{self, Write};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use app::window::{self, Event, Window};
use app::{pad, present};
use game::production::played::live::{Joypad, Live, Timing};
use game::production::played::{self, Content};
use game::production::{
    AdvanceInput, Production, ProductionContent, ProductionRules, ProductionSeed,
};

/// One frame of the console's 60.0988 a second.
const FRAME: Duration = Duration::from_nanos(16_639_267);

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            let _ = writeln!(io::stderr(), "super-metroid: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> io::Result<()> {
    let mut arguments = std::env::args().skip(1);
    if arguments.next().as_deref() != Some("ceres") || arguments.next().is_some() {
        return Err(io::Error::other("usage: super-metroid ceres"));
    }
    let production = admit()?;
    let smoke = std::env::var_os("SM_SMOKE");
    let mut window = Window::open("super-metroid")?;
    writeln!(io::stdout(), "window {}", window.id())?;
    let mut game = Game {
        production,
        held: Joypad::default(),
        pixels: Vec::new(),
        presented: 0,
        fault: None,
    };
    let mut next = Instant::now();
    loop {
        if let Some(path) = &smoke {
            let run_to = window.run_to()?;
            if run_to == window::STOP {
                std::fs::write(path, &game.pixels)?;
                return game.fault.map_or(Ok(()), |fault| {
                    Err(io::Error::other(format!("the game faulted: {fault:?}")))
                });
            }
            if game.presented >= run_to {
                if game.press(&window.wait()?) {
                    return Ok(());
                }
                continue;
            }
        }
        if game.press(&window.events()?) {
            return Ok(());
        }
        game.frame(&mut window)?;
        if smoke.is_some() {
            window.publish_frame(game.presented)?;
        } else {
            next = next.checked_add(FRAME).unwrap_or(next);
            let now = Instant::now();
            match next.checked_duration_since(now) {
                Some(wait) => std::thread::sleep(wait),
                None => next = now,
            }
        }
    }
}

/// A new game at Ceres, admitted from the ROM's content.
fn admit() -> io::Result<Production> {
    let path = std::env::var_os("SM_ROM").unwrap_or_else(|| "rom/sm.smc".into());
    let image = std::fs::read(&path).map_err(|error| {
        io::Error::other(format!("the ROM at {}: {error}", path.to_string_lossy()))
    })?;
    let rom = data::rom::Rom::new(image)
        .map_err(|error| io::Error::other(format!("the ROM: {error:?}")))?;
    let assets = import::played::assets(&rom)
        .map_err(|import::played::Missing(part)| io::Error::other(format!("no {part}")))?;
    let content = Content::new_game(&assets)
        .map_err(|played::Inadmissible(part)| io::Error::other(format!("{part} does not admit")))?;
    let live = Live::ceres(&content, Timing::Ideal)
        .map_err(|fault| io::Error::other(format!("the new game: {fault:?}")))?;
    Production::admit(
        ProductionSeed::Played(Box::new(live)),
        ProductionContent::Played(Box::new(content)),
        ProductionRules::Played(Box::new(played::Rules::reference())),
    )
    .map_err(|fault| io::Error::other(format!("admission: {fault:?}")))
}

/// The game and what the window shows of it.
struct Game {
    production: Production,
    held: Joypad,
    pixels: Vec<u8>,
    presented: u32,
    fault: Option<game::production::ProductionFault>,
}

impl Game {
    /// Hold or let go of the pad's buttons as the keys say, letting go of all when the window
    /// loses focus; whether the window closes.
    fn press(&mut self, events: &[Event]) -> bool {
        for event in events {
            match *event {
                Event::Key { keysym, .. } if keysym == pad::ESCAPE => return true,
                Event::Key { keysym, down } => {
                    if let Some(button) = pad::button(keysym) {
                        self.held = Joypad(if down {
                            self.held.0 | button.0
                        } else {
                            self.held.0 & !button.0
                        });
                    }
                }
                Event::FocusOut => self.held = Joypad::default(),
                Event::Close => return true,
                Event::RunTo => {}
            }
        }
        false
    }

    /// Play a frame and show it; after a fault, show the last picture again.
    fn frame(&mut self, window: &mut Window) -> io::Result<()> {
        if self.fault.is_none() {
            match self.production.advance(AdvanceInput::Played(self.held)) {
                Ok(_) => {
                    if let Some(live) = self.production.played() {
                        let (memory, frame) = live.state().display();
                        present::pixels(
                            &runtime::compose::compose(&memory, &frame),
                            &mut self.pixels,
                        );
                    }
                }
                Err(fault) => {
                    window.title(&format!("super-metroid: {fault:?}"))?;
                    self.fault = Some(fault);
                }
            }
        }
        window.present(&self.pixels)?;
        self.presented = self.presented.saturating_add(1);
        Ok(())
    }
}
