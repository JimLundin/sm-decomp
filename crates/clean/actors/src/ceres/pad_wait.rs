use types::bounded::Bounded;
use types::bounded_quantity;

bounded_quantity! {
    pub struct PadWait(Bounded<u16, 0, { PadWait::LONGEST }>) as u16;
}

impl PadWait {
    pub const LONGEST: u16 = 32_768;
    pub const OVER: Self = Self(Bounded::LOWEST);

    #[must_use]
    pub const fn frames(self) -> u16 {
        self.get()
    }

    pub(crate) fn counted_down(self) -> Option<Self> {
        Self::admitted(self.0.predecessor()).filter(|&left| left != Self::OVER)
    }
}
