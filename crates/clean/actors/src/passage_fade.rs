use serde::{Deserialize, Serialize};

const LAST_DARKENING: u8 = 13;
const LAST_BRIGHTENING: u8 = 14;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FadeFrame(u8);

impl FadeFrame {
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PassageFade {
    Brightening(FadeFrame),
    Darkening(FadeFrame),
}

impl PassageFade {
    #[must_use]
    pub const fn brightening(t: u8) -> Option<Self> {
        if t <= LAST_BRIGHTENING {
            Some(Self::Brightening(FadeFrame(t)))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn darkening(t: u8) -> Option<Self> {
        if t <= LAST_DARKENING {
            Some(Self::Darkening(FadeFrame(t)))
        } else {
            None
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FadeSteps(u8);

impl FadeSteps {
    pub const MOST: u8 = 14;
    pub const NONE: Self = Self(0);

    #[must_use]
    pub const fn new(steps: u8) -> Option<Self> {
        if steps <= Self::MOST {
            Some(Self(steps))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn taken(fade: Option<PassageFade>) -> Self {
        match fade {
            Some(PassageFade::Darkening(t)) => Self(t.get().saturating_add(1)),
            Some(PassageFade::Brightening(t)) => Self(t.get()),
            None => Self::NONE,
        }
    }

    #[must_use]
    pub const fn steps(self) -> u8 {
        self.0
    }

    #[must_use]
    pub const fn under_way(self) -> bool {
        self.0 != Self::NONE.0
    }
}
