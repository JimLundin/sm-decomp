use core::fmt;

use serde::{Deserialize, Serialize};
use types::program::{self, At, Cursor, StepIndex};

use crate::appearance::clip::{ClipSlowdown, Frames, Hold, Step};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Cursor", into = "Cursor")]
pub struct ClipProgress(Cursor);

impl ClipProgress {
    pub const INITIAL: Self = Self(Self::before(StepIndex(0)));

    const fn before(step: StepIndex) -> Cursor {
        Cursor {
            at: At::Before(step),
            hold: program::Frames::ONE,
            counter: None,
        }
    }

    #[must_use]
    pub fn new(step: Step, Frames(time_left): Frames) -> Self {
        let at = step.into();
        let Some(hold) = program::Frames::new(u16::from(time_left)) else {
            return Self(Self::before(at));
        };
        Self(Cursor {
            at: At::On(at),
            hold,
            counter: None,
        })
    }

    #[must_use]
    pub const fn step(self) -> Step {
        let StepIndex(at) = position(self.0);
        let [step, ..] = at.to_le_bytes();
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
        let Some(duration) = hold else {
            return Self::new(step, Frames::NONE);
        };
        let time = slowdowns
            .iter()
            .fold(duration.frames(), |left, &by| left.slowed(by));
        Self::new(step, time)
    }

    pub(crate) fn due_successor(self) -> Option<Step> {
        if self.time_left() > Frames::LAST {
            None
        } else {
            self.step().next()
        }
    }

    pub(crate) const fn for_playback(self) -> Cursor {
        let Self(cursor) = self;
        Cursor {
            at: At::On(position(cursor)),
            ..cursor
        }
    }
}

const fn position(cursor: Cursor) -> StepIndex {
    match cursor.at {
        At::Before(step) | At::On(step) => step,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InvalidClipProgress {
    Unrepresentable,
}

impl fmt::Display for InvalidClipProgress {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str("expected an appearance position and time left of 0 to 255 without a repeat")
    }
}

impl std::error::Error for InvalidClipProgress {}

impl TryFrom<Cursor> for ClipProgress {
    type Error = InvalidClipProgress;

    fn try_from(cursor: Cursor) -> Result<Self, Self::Error> {
        if position(cursor) > StepIndex(usize::from(u8::MAX))
            || cursor.hold.get() > u16::from(u8::MAX)
            || cursor.counter.is_some()
            || matches!(cursor.at, At::Before(_)) && cursor.hold != program::Frames::ONE
        {
            Err(InvalidClipProgress::Unrepresentable)
        } else {
            Ok(Self(cursor))
        }
    }
}

impl From<ClipProgress> for Cursor {
    fn from(ClipProgress(cursor): ClipProgress) -> Self {
        cursor
    }
}
