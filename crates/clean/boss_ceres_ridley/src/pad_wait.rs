#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PadWait(u16);

impl PadWait {
    pub const LONGEST: u16 = 32_768;
    pub const OVER: Self = Self(0);

    #[must_use]
    pub const fn new(frames: u16) -> Option<Self> {
        if frames <= Self::LONGEST {
            Some(Self(frames))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn frames(self) -> u16 {
        self.0
    }

    pub(crate) fn counted_down(self) -> Option<Self> {
        self.0.checked_sub(1).filter(|&left| left != 0).map(Self)
    }
}
