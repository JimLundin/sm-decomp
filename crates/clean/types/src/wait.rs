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
mod tests {
    use super::*;

    /// A wait of up to 5 frames that runs out at 0.
    type OutAtNought = Frames<5>;

    /// A wait of up to 5 frames that runs out at 1.
    type OutAtOne = Frames<5, 1>;

    #[test]
    fn new_holds_min_to_max() {
        assert_eq!(OutAtNought::new(0), Some(OutAtNought::OUT));
        assert_eq!(OutAtNought::new(5), Some(OutAtNought::FULL));
        assert_eq!(OutAtNought::new(6), None);
        assert_eq!(OutAtOne::new(0), None);
        assert_eq!(OutAtOne::new(1), Some(OutAtOne::OUT));
        assert_eq!(OutAtOne::new(5), Some(OutAtOne::FULL));
        assert_eq!(OutAtOne::new(6), None);
        assert_eq!(OutAtNought::FULL.get(), 5);
        assert_eq!(OutAtOne::OUT.get(), 1);
    }

    #[test]
    fn a_wait_with_min_0_runs_out_at_0() {
        assert_eq!(OutAtNought::FULL.counted_down(), OutAtNought::new(4));
        assert_eq!(
            OutAtNought::new(1).unwrap().counted_down(),
            Some(OutAtNought::OUT)
        );
        assert_eq!(OutAtNought::OUT.counted_down(), None);
        assert_eq!(OutAtNought::FULL.spent(), OutAtNought::new(4).unwrap());
        assert_eq!(OutAtNought::OUT.spent(), OutAtNought::OUT);
        assert!(OutAtNought::OUT.is_out());
        assert!(!OutAtNought::new(1).unwrap().is_out());
        assert!(!OutAtNought::FULL.is_out());
    }

    #[test]
    fn a_wait_with_min_1_runs_out_at_1_and_is_never_0() {
        assert_eq!(OutAtOne::FULL.counted_down(), OutAtOne::new(4));
        assert_eq!(
            OutAtOne::new(2).unwrap().counted_down(),
            Some(OutAtOne::OUT)
        );
        assert_eq!(OutAtOne::OUT.counted_down(), None);
        assert_eq!(OutAtOne::OUT.spent(), OutAtOne::OUT);
        assert_eq!(OutAtOne::OUT.spent().get(), 1);
        assert!(OutAtOne::OUT.is_out());
        assert!(!OutAtOne::new(2).unwrap().is_out());
    }

    #[test]
    fn waits_compare_by_frames_left() {
        assert!(OutAtNought::OUT < OutAtNought::FULL);
    }

    #[test]
    fn try_from_takes_min_to_max_and_refuses_a_count_past_them() {
        let refused = Err("a wait's frames are outside its bounds");
        assert_eq!(OutAtNought::try_from(0), Ok(OutAtNought::OUT));
        assert_eq!(OutAtNought::try_from(5), Ok(OutAtNought::FULL));
        assert_eq!(OutAtNought::try_from(6).map(Frames::get), refused);
        assert_eq!(OutAtOne::try_from(0).map(Frames::get), refused);
        assert_eq!(OutAtOne::try_from(1), Ok(OutAtOne::OUT));
        assert_eq!(OutAtOne::try_from(5), Ok(OutAtOne::FULL));
        assert_eq!(OutAtOne::try_from(6).map(Frames::get), refused);
    }
}
