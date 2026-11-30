use serde::{Deserialize, Serialize};
use types::ceres_blackout::FinishedPasses;
use types::{Palette, bounded_quantity};

bounded_quantity! {
    pub struct WaitPasses(Bounded<u8, 1, 60>) as u8;
}

impl WaitPasses {
    pub const WHOLE: Self = Self(types::bounded::Bounded::HIGHEST);

    #[must_use]
    pub const fn counted_down(self) -> Option<Self> {
        Self::admitted(self.0.predecessor())
    }
}

bounded_quantity! {
    pub struct BlackoutLevel(Bounded<u8, 1, 15>) as u8;
}

impl BlackoutLevel {
    pub const FULL: Self = Self(types::bounded::Bounded::HIGHEST);

    #[must_use]
    pub const fn lower(self) -> Option<Self> {
        Self::admitted(self.0.predecessor())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BlackoutLight {
    ForcedBlank,
    Lit(BlackoutLevel),
}

impl BlackoutLight {
    pub const FULL: Self = Self::Lit(BlackoutLevel::FULL);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimerCentiseconds(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TimerActivity {
    Active,
    Retired,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlackoutTimer {
    pub time: TimerCentiseconds,
    pub activity: TimerActivity,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShaftStage {
    Rotating,
    Cleared,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimerSprite(pub u16);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PreparedPicture {
    pub timer_sprites: Vec<TimerSprite>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublishedPicture {
    pub light: BlackoutLight,
    pub timer_sprites: Vec<TimerSprite>,
    pub colours: Palette,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WorkPass {
    Finished,
    Prepared(PreparedPicture),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FlightRoute {
    ZebesFlight,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatusBarFrames(pub u8);

impl StatusBarFrames {
    #[must_use]
    pub const fn counted_up(self) -> Self {
        Self(self.0.wrapping_add(1))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BlackoutPhase {
    Shaft,
    Hold(WaitPasses),
    Fade,
    AwaitBlank,
    Saving(FlightRoute),
    Explosion(FlightRoute),
    Dispatched(FlightRoute),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlackoutState {
    pub phase: BlackoutPhase,
    pub light: BlackoutLight,
    pub published: PublishedPicture,
    pub pass: WorkPass,
    pub timer: BlackoutTimer,
    pub shaft: ShaftStage,
    pub finished: FinishedPasses,
    pub status_bar_frames: StatusBarFrames,
}
