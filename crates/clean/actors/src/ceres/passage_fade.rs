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
