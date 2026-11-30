//! One bounded countdown: the frames left in a wait.

use serde::{Deserialize, Serialize};

/// The frames left in a wait, from `MIN` to `MAX`. The wait runs out at `MIN`: with `MIN` 0 it
/// runs out at 0, and with `MIN` 1 it runs out at 1 and is never 0.
///
/// It loads as its count, and a count outside the bounds is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "u16", into = "u16")]
pub struct Frames<const MAX: u16, const MIN: u16 = 0>(u16);

impl<const MAX: u16, const MIN: u16> Frames<MAX, MIN> {
    /// A full wait: `MAX` frames left.
    pub const FULL: Self = Self(MAX);

    /// A wait that has run out: `MIN` frames left.
    pub const OUT: Self = Self(MIN);

    /// A wait with `frames` left, if it is from `MIN` to `MAX`.
    #[must_use]
    pub const fn new(frames: u16) -> Option<Self> {
        if MIN <= frames && frames <= MAX {
            Some(Self(frames))
        } else {
            None
        }
    }

    /// The frames left.
    #[must_use]
    pub const fn get(self) -> u16 {
        self.0
    }

    /// The wait one frame on, or none once it has run out.
    #[must_use]
    pub const fn counted_down(self) -> Option<Self> {
        if self.is_out() {
            None
        } else {
            Self::new(self.0.saturating_sub(1))
        }
    }

    /// The wait one frame on; a wait that has run out stays run out.
    #[must_use]
    pub const fn spent(self) -> Self {
        match self.counted_down() {
            Some(left) => left,
            None => self,
        }
    }

    /// Whether the wait has run out.
    #[must_use]
    pub const fn is_out(self) -> bool {
        self.0 <= MIN
    }
}

impl<const MAX: u16, const MIN: u16> TryFrom<u16> for Frames<MAX, MIN> {
    type Error = &'static str;

    fn try_from(frames: u16) -> Result<Self, Self::Error> {
        Self::new(frames).ok_or("a wait's frames are outside its bounds")
    }
}

impl<const MAX: u16, const MIN: u16> From<Frames<MAX, MIN>> for u16 {
    fn from(wait: Frames<MAX, MIN>) -> Self {
        wait.get()
    }
}

#[cfg(test)]
mod tests;
