use serde::{Deserialize, Serialize};
use types::{bounded::Bounded, bounded_quantity};

const LAST_DARKENING: u16 = 13;
const LAST_BRIGHTENING: u16 = 14;

bounded_quantity! {
    pub struct DarkFrame(Bounded<u8, 0, LAST_DARKENING>) as u8;
}

bounded_quantity! {
    pub struct BrightFrame(Bounded<u8, 0, LAST_BRIGHTENING>) as u8;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PassageFade {
    Brightening(BrightFrame),
    Darkening(DarkFrame),
}

impl PassageFade {
    #[must_use]
    pub const fn brightening(t: u8) -> Option<Self> {
        match BrightFrame::new(t) {
            Some(frame) => Some(Self::Brightening(frame)),
            None => None,
        }
    }

    #[must_use]
    pub const fn darkening(t: u8) -> Option<Self> {
        match DarkFrame::new(t) {
            Some(frame) => Some(Self::Darkening(frame)),
            None => None,
        }
    }
}

bounded_quantity! {
    pub struct FadeSteps(Bounded<u8, 0, LAST_BRIGHTENING>) as u8;
}

impl FadeSteps {
    pub const MOST: u8 = Self(Bounded::HIGHEST).get();
    pub const NONE: Self = Self(Bounded::LOWEST);

    #[must_use]
    pub const fn taken(fade: Option<PassageFade>) -> Self {
        match fade {
            Some(PassageFade::Darkening(DarkFrame(t))) => Self(t.widened().saturating_successor()),
            Some(PassageFade::Brightening(BrightFrame(t))) => Self(t),
            None => Self::NONE,
        }
    }

    #[must_use]
    pub const fn steps(self) -> u8 {
        self.get()
    }

    #[must_use]
    pub const fn is_under_way(self) -> bool {
        self.get() != Self::NONE.get()
    }
}
