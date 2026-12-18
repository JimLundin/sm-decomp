use super::Progress;
use super::passage::Timing;
use super::{Content, Fault, Frame, FrontScrollSink, Outputs, RoomVideo, Rules, ShaftPictureSink};
use hud::{FinishedFrames, FrameCount};
use play::{RoomCounts, RoomSequences};
use rooms::doors::Finishing;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct State {
    #[serde(with = "SavedFrameCount")]
    pub count: FrameCount,
    pub finished_frames: u16,
    pub random: shared_random::RandomSequence,
}

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(remote = "FrameCount")]
struct SavedFrameCount(u8);

impl State {
    #[must_use]
    pub fn after_intro_frame(self, done: rooms::doors::PassageWork) -> Self {
        self.after(
            done.finishing(),
            if done.is_ready() {
                draw(self.random)
            } else {
                self.random
            },
        )
    }

    pub(super) fn drawn(
        self,
        timing: Timing,
        supplied: Option<shared_random::RandomSequence>,
    ) -> shared_random::RandomSequence {
        RoomSequences {
            carried: self.random,
            supplied,
        }
        .opening(timing.work_begun)
    }

    pub(super) const fn after(
        self,
        finishing: Finishing,
        random: shared_random::RandomSequence,
    ) -> Self {
        let counts = RoomCounts {
            frame: self.count,
            finished: FinishedFrames(self.finished_frames),
        }
        .after(finishing);
        Self {
            count: counts.frame,
            finished_frames: counts.finished.0,
            random,
        }
    }
}

#[must_use]
pub(super) const fn parity(count: u16) -> types::Parity {
    if count & 1 == 0 {
        types::Parity::Even
    } else {
        types::Parity::Odd
    }
}

impl State {
    #[must_use]
    pub const fn opening(finished_frames: u16, random: shared_random::RandomSequence) -> Self {
        Self {
            count: FrameCount(finished_frames.to_le_bytes()[0]),
            finished_frames,
            random,
        }
    }

    pub(super) fn after_opening(self, finished: u16, drawn: u16) -> Self {
        let mut random = self.random;
        for _ in 0..drawn {
            shared_random::advance_random(&mut random);
        }
        Self::opening(self.finished_frames.wrapping_add(finished), random)
    }
}

pub(super) fn draw(mut random: shared_random::RandomSequence) -> shared_random::RandomSequence {
    shared_random::advance_random(&mut random);
    random
}

pub(super) struct RoomWork<'state, 'input> {
    pub state: &'state mut super::State,
    pub owners: (
        &'state mut RoomVideo,
        &'state mut State,
        &'state mut Progress,
    ),
    pub frame: Frame<'input>,
    pub admitted: (
        &'state Content,
        &'state Rules,
        (ShaftPictureSink, FrontScrollSink),
    ),
}

impl play::RoomWork for RoomWork<'_, '_> {
    type Outcome = Outputs;
    type Refusal = Fault;

    fn preparation(self) -> Result<Self::Outcome, Self::Refusal> {
        let (room_video, clock, progress) = self.owners;
        let (content, rules, _) = self.admitted;
        self.state.prepare(
            (room_video, clock, progress),
            self.frame.passing,
            (content, rules),
        )
    }

    fn passage(self) -> Result<Self::Outcome, Self::Refusal> {
        self.state.pass(self.owners, self.frame, self.admitted)
    }

    fn play(self) -> Result<Self::Outcome, Self::Refusal> {
        self.state.play(self.owners, self.frame, self.admitted)
    }
}

#[cfg(test)]
mod tests;
