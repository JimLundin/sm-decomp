//! Whether the main loop's pass finished by a cut, and the count of finished frames.

use serde::{Deserialize, Serialize};

/// How the main loop's pass ended: unfinished, or finished by a cut, bringing `P`: the buttons
/// just pressed, a reply, or nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cut<P = ()> {
    /// The pass hasn't finished: its work runs on.
    Unfinished,
    /// The pass finished, bringing this.
    Finished(P),
}

impl<P> Cut<P> {
    /// Whether the pass finished.
    #[must_use]
    pub const fn is_finished(&self) -> bool {
        match self {
            Self::Unfinished => false,
            Self::Finished(_) => true,
        }
    }
}

/// What the pass after a cut does: begin new work, or continue the work it was doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum NextCut {
    /// The next pass begins new work.
    BeginsNewWork,
    /// The next pass continues the work it was doing.
    ContinuesWork,
}

/// A count of finished frames: 16 bits, wrapping from 65,535 to 0. A lag frame isn't a finished
/// frame. Which event restarts the count, if any, is each model's rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FinishedFrames(pub u16);

impl FinishedFrames {
    /// No frame finished yet.
    pub const ZERO: Self = Self(0);

    /// The count with one more finished frame, wrapping from 65,535 to 0.
    #[must_use]
    pub const fn counted_up(self) -> Self {
        Self(self.0.wrapping_add(1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ControllerButton, FrameEnd, set_of};

    #[test]
    fn only_a_finished_pass_is_finished() {
        assert!(!Cut::<()>::Unfinished.is_finished());
        assert!(Cut::Finished(()).is_finished());
        assert!(Cut::Finished(7_u8).is_finished());
    }

    #[test]
    fn finished_frames_count_up_and_wrap_from_65535_to_0() {
        assert_eq!(FinishedFrames::ZERO.counted_up(), FinishedFrames(1));
        assert_eq!(FinishedFrames(u16::MAX).counted_up(), FinishedFrames::ZERO);
    }

    #[test]
    fn frame_end_gives_its_passes_oldest_first() {
        let first = set_of([ControllerButton::A]);
        let second = set_of([ControllerButton::Start, ControllerButton::Up]);
        assert_eq!(FrameEnd::NoneFinished.passes(), []);
        assert_eq!(FrameEnd::OneFinished(first).passes(), [first].as_slice());
        assert_eq!(
            FrameEnd::TwoFinished([first, second]).passes(),
            [first, second].as_slice()
        );
    }
}
