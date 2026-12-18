use serde::{Deserialize, Serialize};

use render::light::{FadeCount, ScreenLight};

const LONGEST_DEMO_WAIT: u16 = 32_767;
const SLOWEST_LEAVE_PACE: u8 = 128;
const REFERENCE_DEMO_WAIT: u16 = 900;
const REFERENCE_LEAVE_PACE: u8 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct DemoWait(u16);

impl DemoWait {
    pub const REFERENCE: Self = Self(REFERENCE_DEMO_WAIT);

    #[must_use]
    pub const fn new(frames: u16) -> Option<Self> {
        if frames >= 1 && frames <= LONGEST_DEMO_WAIT {
            Some(Self(frames))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn get(self) -> u16 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct LeavePace(u8);

impl LeavePace {
    pub const REFERENCE: Self = Self(REFERENCE_LEAVE_PACE);

    #[must_use]
    pub const fn new(frames: u8) -> Option<Self> {
        if frames >= 1 && frames <= SLOWEST_LEAVE_PACE {
            Some(Self(frames))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u16", into = "u16")]
pub struct DemoCountdown(u16);

impl DemoCountdown {
    pub const RAN_OUT: Self = Self(0);

    #[must_use]
    pub const fn new(frames: u16) -> Option<Self> {
        if frames <= LONGEST_DEMO_WAIT {
            Some(Self(frames))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn whole(wait: DemoWait) -> Self {
        Self(wait.0)
    }

    #[must_use]
    pub const fn counted_down(self) -> Self {
        Self(self.0.saturating_sub(1))
    }

    #[must_use]
    pub const fn get(self) -> u16 {
        self.0
    }
}

impl TryFrom<u16> for DemoCountdown {
    type Error = &'static str;

    fn try_from(frames: u16) -> Result<Self, Self::Error> {
        Self::new(frames).ok_or("a demo countdown must be 0 to 32,767")
    }
}

impl From<DemoCountdown> for u16 {
    fn from(countdown: DemoCountdown) -> Self {
        countdown.get()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TitleStage {
    Begun,
    Loading,
    SkipDimming,
    Preparing,
    Brightening,
    TitleScreen {
        countdown: DemoCountdown,
    },
    Leaving {
        countdown: DemoCountdown,
        next_dim: FadeCount,
    },
    OpeningPlays,
    DemoBegins,
    FileSelectBegins,
}

impl TitleStage {
    #[must_use]
    pub const fn countdown(self) -> Option<DemoCountdown> {
        match self {
            Self::TitleScreen { countdown } | Self::Leaving { countdown, .. } => Some(countdown),
            Self::DemoBegins => Some(DemoCountdown::RAN_OUT),
            Self::Begun
            | Self::Loading
            | Self::SkipDimming
            | Self::Preparing
            | Self::Brightening
            | Self::OpeningPlays
            | Self::FileSelectBegins => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TitleState {
    pub stage: TitleStage,
    pub screen: ScreenLight,
}

impl TitleState {
    #[must_use]
    pub const fn begun(screen: ScreenLight) -> Self {
        Self {
            stage: TitleStage::Begun,
            screen,
        }
    }
}
