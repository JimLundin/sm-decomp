use render::light::ScreenLight;
use serde::{Deserialize, Serialize};
use types::bounded::next_byte;
use types::bounded_quantity;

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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimerCentiseconds(pub u32);

impl TimerCentiseconds {
    #[must_use]
    pub const fn to_le_bytes(self) -> [u8; 4] {
        self.0.to_le_bytes()
    }
}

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
pub struct BlackoutPicture {
    pub light: ScreenLight,
    pub timer_sprites: Vec<TimerSprite>,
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FinishedPasses(pub u16);

impl FinishedPasses {
    #[must_use]
    pub const fn counted_up(self) -> Self {
        self.counted_on(CompletedFrames::ONE)
    }

    #[must_use]
    pub const fn counted_on(self, completed: CompletedFrames) -> Self {
        Self(
            types::bounded::add_words(self.0, completed.get())
                .value
                .get(),
        )
    }

    #[must_use]
    pub const fn completed(self) -> u16 {
        self.0
    }
}

bounded_quantity! {
    pub struct CompletedFrames(Bounded<core::num::NonZeroU16, 1, { u16::MAX }>) as u16;
}

impl CompletedFrames {
    pub const ONE: Self = Self(types::bounded::Bounded::LOWEST);
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatusBarFrames(pub u8);

impl StatusBarFrames {
    #[must_use]
    pub const fn counted_up(self) -> Self {
        Self(next_byte(self.0))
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
    pub light: ScreenLight,
    pub published: BlackoutPicture,
    pub pass: WorkPass,
    pub timer: BlackoutTimer,
    pub shaft: ShaftStage,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Counts {
    pub finished: FinishedPasses,
    pub status_bar_frames: StatusBarFrames,
}
