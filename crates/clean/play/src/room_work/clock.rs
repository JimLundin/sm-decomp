use hud::{FinishedFrames, FrameCount};
use rooms::doors::Finishing;
use session::modes::WorkStart;
use shared_random::{RandomSequence, work_start_draw};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoomSequences {
    pub carried: RandomSequence,
    pub supplied: Option<RandomSequence>,
}

impl RoomSequences {
    #[must_use]
    pub fn opening(self, work: WorkStart) -> RandomSequence {
        let mut sequence = self.supplied.unwrap_or(self.carried);
        if work.began() {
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
        let finished = FinishedFrames(previously_finished.wrapping_add(1));
        match finishing {
            Finishing::Overrun => self,
            Finishing::Finished => Self {
                frame: FrameCount(frame.wrapping_add(1)),
                finished,
            },
            Finishing::Restarts(_) => Self {
                frame: RESTARTED_FRAME_COUNT,
                finished,
            },
        }
    }
}
