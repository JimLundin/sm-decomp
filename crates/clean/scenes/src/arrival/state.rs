use serde::{Deserialize, Serialize};

use render::light::{FadeCount, ScreenLight};
use types::{bounded::Bounded, bounded_quantity};

bounded_quantity! {
    pub struct PauseFrames(Bounded<u8, 1, 20>) as u8;
}

impl PauseFrames {
    pub const FIRST: Self = Self(Bounded::LOWEST);

    #[must_use]
    pub const fn one_more(self) -> Option<Self> {
        Self::admitted(self.0.successor())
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
    pub brightness: ScreenLight,
    pub count: FadeCount,
    pub status_bar: StatusBarWait,
}

impl ArrivalState {
    #[must_use]
    pub const fn room_preparation(&self) -> types::RoomPreparation {
        match self.stage {
            ArrivalStage::Preparing => types::RoomPreparation::Preparing,
            ArrivalStage::FadingIn | ArrivalStage::Playing => types::RoomPreparation::Ready,
        }
    }

    #[must_use]
    pub const fn new_game(brightness: ScreenLight) -> Self {
        Self {
            stage: ArrivalStage::Preparing,
            brightness,
            count: FadeCount::ZERO,
            status_bar: StatusBarWait::NotBegun,
        }
    }
}
