#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WakeWait(u16);

impl WakeWait {
    pub const LONGEST: u16 = 32_768;

    #[must_use]
    pub const fn new(frames: u16) -> Option<Self> {
        if frames != 0 && frames <= Self::LONGEST {
            Some(Self(frames))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn frames(self) -> u16 {
        self.0
    }

    #[must_use]
    pub const fn first_count(self) -> RidleyWait {
        RidleyWait(self.0.saturating_sub(1))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RidleyWait(u16);

impl RidleyWait {
    pub const LONGEST: u16 = 32_767;

    #[must_use]
    pub const fn new(runs: u16) -> Option<Self> {
        if runs <= Self::LONGEST {
            Some(Self(runs))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn runs(self) -> u16 {
        self.0
    }

    #[must_use]
    pub const fn counted_down(self) -> Option<Self> {
        match self.0.checked_sub(1) {
            Some(runs) => Some(Self(runs)),
            None => None,
        }
    }
}
