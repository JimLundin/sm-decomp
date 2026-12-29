use hud::{FinishedFrames, FrameCount};
use rooms::doors::Finishing;
use session::modes::WorkStart;
use shared_random::{RandomSequence, work_start_draw};
use types::bounded::{add_words, next_byte};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoomSequences {
    pub carried: RandomSequence,
    pub supplied: Option<RandomSequence>,
}

impl RoomSequences {
    #[must_use]
    pub fn opening(self, work: WorkStart) -> RandomSequence {
        let Self { carried, supplied } = self;
        let mut sequence = supplied.unwrap_or(carried);
        if work.has_begun() {
            let _ = work_start_draw(&mut sequence);
        }
        sequence
    }
}

const RESTARTED_FRAME_COUNT: FrameCount = FrameCount(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoomCounts {
    pub frame: FrameCount,
    pub finished: FinishedFrames,
}

impl RoomCounts {
    #[must_use]
    pub const fn after(self, finishing: Finishing) -> Self {
        let Self {
            frame: FrameCount(frame),
            finished: FinishedFrames(previously_finished),
        } = self;
        let finished = FinishedFrames(add_words(previously_finished, 1).value.get());
        match finishing {
            Finishing::Overrun => self,
            Finishing::Finished => Self {
                frame: FrameCount(next_byte(frame)),
                finished,
            },
            Finishing::Restarts(_) => Self {
                frame: RESTARTED_FRAME_COUNT,
                finished,
            },
        }
    }
}
