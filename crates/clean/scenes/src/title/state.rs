use serde::{Deserialize, Serialize};

use render::light::{FadeCount, ScreenLight};
use types::{bounded::Bounded, bounded_quantity};

const LONGEST_DEMO_WAIT: u16 = 32_767;
const SLOWEST_LEAVE_PACE: u16 = 128;
const REFERENCE_DEMO_WAIT: u16 = 900;
const REFERENCE_LEAVE_PACE: u16 = 2;

bounded_quantity! {
    pub struct DemoWait(Bounded<u16, 1, LONGEST_DEMO_WAIT>) as u16;
}

impl DemoWait {
    pub const REFERENCE: Self = Self(Bounded::constant::<REFERENCE_DEMO_WAIT>());
}

bounded_quantity! {
    pub struct LeavePace(Bounded<u8, 1, SLOWEST_LEAVE_PACE>) as u8;
}

impl LeavePace {
    pub const REFERENCE: Self = Self(Bounded::constant::<REFERENCE_LEAVE_PACE>());
}

bounded_quantity! {
    pub struct DemoCountdown(Bounded<u16, 0, LONGEST_DEMO_WAIT>) as u16;
}

impl DemoCountdown {
    pub const RAN_OUT: Self = Self(Bounded::LOWEST);

    #[must_use]
    pub const fn whole(DemoWait(wait): DemoWait) -> Self {
        Self(wait.widened())
    }

    #[must_use]
    pub const fn counted_down(self) -> Self {
        Self(self.0.saturating_predecessor())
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
    pub const fn way_out(self) -> Option<Self> {
        match self {
            Self::OpeningPlays | Self::DemoBegins | Self::FileSelectBegins => Some(self),
            Self::Begun
            | Self::Loading
            | Self::SkipDimming
            | Self::Preparing
            | Self::Brightening
            | Self::TitleScreen { .. }
            | Self::Leaving { .. } => None,
        }
    }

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
