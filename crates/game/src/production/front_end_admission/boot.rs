use super::{Production, front_end};
use flow::modes::{IntroCutTiming, MusicLoadTiming, OpeningWorkTiming};
use player::controls::ControllerSample;
pub use scenes::boot::CutEnd;
use scenes::boot::{DriverUpload, SETTLING, SOUND_LOADING};
use scenes::menu::FrameEnd;
use types::{ControllerButton, Set};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Poll {
    Read,
    Hold,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timing {
    pub work: CutEnd,
    pub poll: Poll,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    SoundDriverUpload,
    OutsideBoot,
    EndOfInput,
    FrontEnd(front_end::Fault),
}

pub struct Player<'a> {
    game: &'a mut Production,
    pad: ControllerSample,
}

pub struct Frame<'a> {
    pub game: &'a Production,
    pub pad: ControllerSample,
    pub report: front_end::FrameReport,
}

impl<'a> Player<'a> {
    pub fn new(game: &'a mut Production) -> Self {
        Self {
            game,
            pad: ControllerSample {
                held: Set::default(),
                pressed: Set::default(),
            },
        }
    }

    pub fn step(
        &mut self,
        timing: Timing,
        sample: impl FnOnce() -> Option<Set<ControllerButton>>,
    ) -> Result<Frame<'_>, Stop> {
        let Some(front_end::State::PowerOn(boot)) = self.game.front_end() else {
            return Err(Stop::OutsideBoot);
        };
        if boot.position == SOUND_LOADING {
            return Err(Stop::SoundDriverUpload);
        }
        if boot.position == SETTLING {
            return Err(Stop::OutsideBoot);
        }
        let next = match timing.poll {
            Poll::Read => {
                let held = sample().ok_or(Stop::EndOfInput)?;
                ControllerSample {
                    pressed: Set::from_fn(|key| held.contains(key) && !self.pad.held.contains(key)),
                    held,
                }
            }
            Poll::Hold => self.pad,
        };
        let report = self
            .game
            .advance_front_end(cut(timing.work, self.pad))
            .map_err(Stop::FrontEnd)?;
        self.pad = next;
        Ok(Frame {
            game: self.game,
            pad: next,
            report,
        })
    }
}

const fn cut(work: CutEnd, pad: ControllerSample) -> front_end::Cut {
    front_end::Cut {
        end: front_end::FrameInput {
            work: match work {
                CutEnd::Finished => FrameEnd::OneFinished(pad.pressed),
                CutEnd::Unfinished => FrameEnd::NoneFinished,
            },
            upload: DriverUpload::Continuing,
            load: MusicLoadTiming::NoReturn,
            work_end: OpeningWorkTiming::AtFrameEnd,
        },
        in_flight: pad.pressed,
        intro: IntroCutTiming::Ordinary,
    }
}
