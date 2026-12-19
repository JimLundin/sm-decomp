use types::bounded_quantity;

pub const HAZE_BAND_COUNT: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HazeColour {
    Red,
    Green,
    Blue,
}

bounded_quantity! {
    pub struct HazePeak(Bounded<u8, 0, 16>) as u8;
}

impl HazePeak {
    #[must_use]
    pub const fn level_to_prepare(self) -> Option<HazeLevel> {
        HazeLevel::new(self.get())
    }
}

bounded_quantity! {
    pub struct HazeLevel(Bounded<u8, 0, 15>) as u8;
}

impl HazeLevel {
    #[must_use]
    pub const fn dimmed(self) -> Self {
        Self(self.0.saturating_predecessor())
    }

    #[must_use]
    pub const fn following_peak(self) -> HazePeak {
        HazePeak(self.0.widened().saturating_successor())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct HazeBands(pub [HazeLevel; HAZE_BAND_COUNT]);

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum HazeFade {
    Brightening(HazePeak),
    Steady,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HazeState {
    pub colour: HazeColour,
    pub fade: HazeFade,
    pub bands: HazeBands,
}
