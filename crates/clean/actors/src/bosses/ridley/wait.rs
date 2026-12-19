use types::bounded::Bounded;
use types::bounded_quantity;

bounded_quantity! {
    pub struct WakeWait(Bounded<u16, 1, { WakeWait::LONGEST }>) as u16;
}

impl WakeWait {
    pub const LONGEST: u16 = 32_768;

    #[must_use]
    pub const fn frames(self) -> u16 {
        self.get()
    }

    #[must_use]
    pub const fn first_count(self) -> RidleyWait {
        match RidleyWait::new(self.get().saturating_sub(1)) {
            Some(count) => count,
            None => RidleyWait(Bounded::HIGHEST),
        }
    }
}

bounded_quantity! {
    pub struct RidleyWait(Bounded<u16, 0, { RidleyWait::LONGEST }>) as u16;
}

impl RidleyWait {
    pub const LONGEST: u16 = 32_767;

    #[must_use]
    pub const fn runs(self) -> u16 {
        self.get()
    }

    #[must_use]
    pub const fn counted_down(self) -> Option<Self> {
        Self::admitted(self.0.predecessor())
    }
}
