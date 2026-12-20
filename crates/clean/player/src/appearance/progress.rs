use core::fmt;

use serde::{Deserialize, Serialize};
use types::program::{At, Cursor, Frames as ProgramFrames, StepIndex};

use crate::appearance::clip::{ClipSlowdown, Frames, Hold, Step};

/// The selected clip position and its exact time left.
///
/// The shared cursor requires a positive hold. `On(step)` stores a positive
/// time as given, and `Before(step)` with hold one stores zero. Both select
/// `step`, which remains available to drawing even with zero left.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Cursor", into = "Cursor")]
pub struct ClipProgress(Cursor);

impl ClipProgress {
    pub const INITIAL: Self = Self(Cursor {
        at: At::Before(StepIndex(0)),
        hold: ProgramFrames::ONE,
        counter: None,
    });

    #[must_use]
    pub fn new(step: Step, time_left: Frames) -> Self {
        let at = step.into();
        let Some(hold) = ProgramFrames::new(u16::from(time_left.0)) else {
            return Self(Cursor {
                at: At::Before(at),
                ..Self::INITIAL.0
            });
        };
        Self(Cursor {
            at: At::On(at),
            hold,
            counter: None,
        })
    }

    #[must_use]
    pub const fn step(self) -> Step {
        let [step, ..] = position(self.0).0.to_le_bytes();
        Step(step)
    }

    #[must_use]
    pub const fn time_left(self) -> Frames {
        match self.0.at {
            At::Before(_) => Frames::NONE,
            At::On(_) => {
                let [time, _] = self.0.hold.get().to_le_bytes();
                Frames(time)
            }
        }
    }

    pub(crate) fn on(step: Step, hold: Option<Hold>, slowdowns: &[ClipSlowdown]) -> Self {
        let Some(hold) = hold else {
            return Self::new(step, Frames::NONE);
        };
        let time = slowdowns
            .iter()
            .fold(hold.frames(), |left, &by| left.slowed(by));
        Self::new(step, time)
    }

    pub(crate) fn due_successor(self) -> Option<Step> {
        if self.time_left() > Frames::LAST {
            return None;
        }
        self.step().next()
    }

    // A zero-time selection is already on its step. Run from its successor,
    // just as for a selection with one frame left.
    pub(crate) const fn for_playback(self) -> Cursor {
        Cursor {
            at: At::On(position(self.0)),
            ..self.0
        }
    }
}

const fn position(cursor: Cursor) -> StepIndex {
    match cursor.at {
        At::Before(step) | At::On(step) => step,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidClipProgress;

impl fmt::Display for InvalidClipProgress {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str("expected an appearance position and time left of 0 to 255 without a repeat")
    }
}

impl std::error::Error for InvalidClipProgress {}

impl TryFrom<Cursor> for ClipProgress {
    type Error = InvalidClipProgress;

    fn try_from(cursor: Cursor) -> Result<Self, Self::Error> {
        if position(cursor).0 > usize::from(u8::MAX)
            || cursor.hold.get() > u16::from(u8::MAX)
            || cursor.counter.is_some()
            || matches!(cursor.at, At::Before(_)) && cursor.hold != ProgramFrames::ONE
        {
            return Err(InvalidClipProgress);
        }
        Ok(Self(cursor))
    }
}

impl From<ClipProgress> for Cursor {
    fn from(progress: ClipProgress) -> Self {
        progress.0
    }
}
