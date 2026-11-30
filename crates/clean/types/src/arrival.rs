use serde::{Deserialize, Serialize};

use crate::brightness::Brightness;

const MOST_FADE_FRAMES: u16 = 32_768;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u16", into = "u16")]
pub struct FadeFrames(u16);

impl FadeFrames {
    pub const NONE: Self = Self(0);
    pub const ONE: Self = Self(1);

    #[must_use]
    pub const fn new(frames: u16) -> Option<Self> {
        if frames <= MOST_FADE_FRAMES {
            Some(Self(frames))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn get(self) -> u16 {
        self.0
    }

    #[must_use]
    pub const fn counted_down(self) -> Option<Self> {
        match self.0.checked_sub(1) {
            Some(frames) => Some(Self(frames)),
            None => None,
        }
    }
}

impl TryFrom<u16> for FadeFrames {
    type Error = &'static str;

    fn try_from(frames: u16) -> Result<Self, Self::Error> {
        Self::new(frames).ok_or("fade frames must be 0 to 32768")
    }
}

impl From<FadeFrames> for u16 {
    fn from(frames: FadeFrames) -> Self {
        frames.get()
    }
}

const MUSIC_PAUSE: u8 = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct PauseFrames(u8);

impl PauseFrames {
    pub const FIRST: Self = Self(1);

    #[must_use]
    pub const fn new(frames: u8) -> Option<Self> {
        if frames >= 1 && frames <= MUSIC_PAUSE {
            Some(Self(frames))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }

    #[must_use]
    pub fn one_more(self) -> Option<Self> {
        self.0.checked_add(1).and_then(Self::new)
    }
}

impl TryFrom<u8> for PauseFrames {
    type Error = &'static str;

    fn try_from(frames: u8) -> Result<Self, Self::Error> {
        Self::new(frames).ok_or("pause frames must be 1 to 20")
    }
}

impl From<PauseFrames> for u8 {
    fn from(frames: PauseFrames) -> Self {
        frames.get()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StatusBarWait {
    NotBegun,
    Pausing(PauseFrames),
    Up,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ArrivalStage {
    Preparing,
    FadingIn,
    Playing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArrivalState {
    pub stage: ArrivalStage,
    pub brightness: Brightness,
    pub count: FadeFrames,
    pub status_bar: StatusBarWait,
}

impl ArrivalState {
    #[must_use]
    pub const fn new_game(brightness: Brightness) -> Self {
        Self {
            stage: ArrivalStage::Preparing,
            brightness,
            count: FadeFrames::NONE,
            status_bar: StatusBarWait::NotBegun,
        }
    }
}
