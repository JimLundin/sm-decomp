use core::num;

use serde::{Deserialize, Serialize};

pub const WARNING_GLOW_LOOKS: usize = 16;
const HEADING_RUNS: u8 = 128;
const SUBTITLE_RUNS: u8 = 32;

pub type HeadingHold = WarningHold<HEADING_RUNS>;
pub type SubtitleHold = WarningHold<SUBTITLE_RUNS>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct WarningHold<const MAX: u8>(num::NonZeroU8);

impl<const MAX: u8> WarningHold<MAX> {
    #[must_use]
    pub const fn new(left: u8) -> Option<Self> {
        if left > MAX {
            return None;
        }
        match num::NonZeroU8::new(left) {
            Some(left) => Some(Self(left)),
            None => None,
        }
    }

    #[must_use]
    pub const fn get(self) -> u8 {
        self.0.get()
    }

    #[must_use]
    pub const fn spend(self) -> Option<Self> {
        Self::new(self.get().saturating_sub(1))
    }
}

impl HeadingHold {
    pub const FULL: Self = Self(num::NonZeroU8::new(HEADING_RUNS).unwrap());
}

impl SubtitleHold {
    pub const FULL: Self = Self(num::NonZeroU8::new(SUBTITLE_RUNS).unwrap());
}

impl<const MAX: u8> TryFrom<u8> for WarningHold<MAX> {
    type Error = &'static str;

    fn try_from(left: u8) -> Result<Self, Self::Error> {
        Self::new(left).ok_or("warning hold outside phase range")
    }
}

impl<const MAX: u8> From<WarningHold<MAX>> for u8 {
    fn from(hold: WarningHold<MAX>) -> Self {
        hold.get()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WarningArtProgress(num::NonZeroUsize);

impl WarningArtProgress {
    #[must_use]
    pub const fn new(loaded: usize, schedule_len: usize) -> Option<Self> {
        if loaded >= schedule_len {
            return None;
        }
        match num::NonZeroUsize::new(loaded) {
            Some(loaded) => Some(Self(loaded)),
            None => None,
        }
    }

    #[must_use]
    pub const fn get(self) -> usize {
        self.0.get()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TypingWait {
    Ready,
    OneRun,
    TwoRuns,
}

impl TypingWait {
    #[must_use]
    pub const fn spend(self) -> Option<Self> {
        match self {
            Self::Ready => None,
            Self::OneRun => Some(Self::Ready),
            Self::TwoRuns => Some(Self::OneRun),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StrokeBeat {
    Silent,
    Audible,
}

impl StrokeBeat {
    #[must_use]
    pub const fn flip(self) -> Self {
        match self {
            Self::Silent => Self::Audible,
            Self::Audible => Self::Silent,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WarningTypingProgress {
    pub consumed: usize,
    pub wait: TypingWait,
    pub beat: StrokeBeat,
}

impl WarningTypingProgress {
    pub const START: Self = Self {
        consumed: 0,
        wait: TypingWait::Ready,
        beat: StrokeBeat::Silent,
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WarningPhase {
    WarningReady,
    SettingArt(WarningArtProgress),
    Heading(HeadingHold),
    SubtitleWait {
        left: SubtitleHold,
        typing: WarningTypingProgress,
    },
    Typing(WarningTypingProgress),
    EscapeReady,
    Escape,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct WarningGlow(u8);

impl WarningGlow {
    pub const FIRST: Self = Self(0);

    #[must_use]
    pub fn new(look: u8) -> Option<Self> {
        if usize::from(look) < WARNING_GLOW_LOOKS {
            Some(Self(look))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }

    #[must_use]
    pub fn advance(self) -> Self {
        Self::new(self.0.saturating_add(1)).unwrap_or(Self::FIRST)
    }
}

impl TryFrom<u8> for WarningGlow {
    type Error = &'static str;

    fn try_from(look: u8) -> Result<Self, Self::Error> {
        Self::new(look).ok_or("warning glow must be 0 through 15")
    }
}

impl From<WarningGlow> for u8 {
    fn from(look: WarningGlow) -> Self {
        look.get()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WarningState {
    pub phase: WarningPhase,
    pub glow: WarningGlow,
}

impl WarningState {
    #[must_use]
    pub const fn ready() -> Self {
        Self {
            phase: WarningPhase::WarningReady,
            glow: WarningGlow::FIRST,
        }
    }
}
