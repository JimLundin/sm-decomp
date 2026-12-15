use super::passage::Passing;
use hud::FrameCount;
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
            finishing(done),
            if done == rooms::doors::PassageWork::Ready {
                draw(self.random)
            } else {
                self.random
            },
        )
    }

    pub(super) fn drawn(self, passing: &Passing) -> shared_random::RandomSequence {
        let mut random = passing.random.unwrap_or(self.random);
        if passing.work_begun.began() {
            shared_random::work_start_draw(&mut random);
        }
        random
    }

    pub(super) const fn after(
        self,
        finishing: Finishing,
        random: shared_random::RandomSequence,
    ) -> Self {
        Self {
            count: counted(self.count, finishing),
            finished_frames: finished(self.finished_frames, finishing),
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Counts {
    pub finished_frames: u16,
    pub random: shared_random::RandomSequence,
}

impl Counts {
    #[must_use]
    pub const fn before_room(self) -> State {
        State {
            count: FrameCount(self.finished_frames.to_le_bytes()[0]),
            finished_frames: self.finished_frames,
            random: self.random,
        }
    }

    pub(super) fn after(self, finished: u16, drawn: u16) -> Self {
        let mut random = self.random;
        for _ in 0..drawn {
            shared_random::advance_random(&mut random);
        }
        Self {
            finished_frames: self.finished_frames.wrapping_add(finished),
            random,
        }
    }
}

pub(super) fn draw(mut random: shared_random::RandomSequence) -> shared_random::RandomSequence {
    shared_random::advance_random(&mut random);
    random
}

pub(super) const fn finishing(done: rooms::doors::PassageWork) -> Finishing {
    match done {
        rooms::doors::PassageWork::Ready => Finishing::Finished,
        rooms::doors::PassageWork::Pending => Finishing::Overrun,
    }
}

const fn counted(frame: FrameCount, finishing: Finishing) -> FrameCount {
    match finishing {
        Finishing::Overrun => frame,
        Finishing::Finished => FrameCount(frame.0.wrapping_add(1)),
        Finishing::Restarts(_) => FrameCount(1),
    }
}

pub(super) const fn finished(count: u16, finishing: Finishing) -> u16 {
    match finishing {
        Finishing::Overrun => count,
        Finishing::Finished | Finishing::Restarts(_) => count.wrapping_add(1),
    }
}

#[cfg(test)]
mod tests;
