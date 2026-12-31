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
    InvalidController,
    InvalidTiming,
    FrontEnd(front_end::Fault),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stopped {
    pub held: usize,
    pub reason: Stop,
}

pub struct Player<'a> {
    game: &'a mut Production,
    pad: ControllerSample,
    held: usize,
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
            held: 0,
            pad: ControllerSample {
                held: Set::default(),
                pressed: Set::default(),
            },
        }
    }

    pub fn play(
        &mut self,
        schedule: impl Iterator<Item = Option<Timing>>,
        mut sample: impl FnMut(usize) -> Result<Set<ControllerButton>, Stop>,
        mut present: impl FnMut(usize, Frame<'_>),
    ) -> Result<usize, Stopped> {
        for entry in schedule {
            let held = self.held;
            let cut = held.strict_add(1);
            let frame = self
                .step(entry, || sample(cut))
                .map_err(|reason| Stopped { held, reason })?;
            present(cut, frame);
        }
        Ok(self.held)
    }

    pub fn step(
        &mut self,
        entry: Option<Timing>,
        sample: impl FnOnce() -> Result<Set<ControllerButton>, Stop>,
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
        let timing = entry.ok_or(Stop::InvalidTiming)?;
        let next = match timing.poll {
            Poll::Read => {
                let held = sample()?;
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
        self.held = self.held.strict_add(1);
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
