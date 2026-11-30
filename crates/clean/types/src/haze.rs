pub const HAZE_BAND_COUNT: usize = 16;
const MAX_LEVEL: u8 = 15;
const SETTLE_PEAK: u8 = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HazeColour {
    Red,
    Green,
    Blue,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "u8")]
pub struct HazePeak(u8);

impl HazePeak {
    #[must_use]
    pub const fn new(peak: u8) -> Option<Self> {
        if peak <= SETTLE_PEAK {
            Some(Self(peak))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }

    #[must_use]
    pub const fn level_to_prepare(self) -> Option<HazeLevel> {
        HazeLevel::new(self.0)
    }
}

impl TryFrom<u8> for HazePeak {
    type Error = &'static str;

    fn try_from(peak: u8) -> Result<Self, Self::Error> {
        Self::new(peak).ok_or("haze peak must be in 0..=16")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "u8")]
pub struct HazeLevel(u8);

impl HazeLevel {
    #[must_use]
    pub const fn new(level: u8) -> Option<Self> {
        if level <= MAX_LEVEL {
            Some(Self(level))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }

    #[must_use]
    pub const fn dimmed(self) -> Self {
        Self(self.0.saturating_sub(1))
    }

    #[must_use]
    pub const fn following_peak(self) -> HazePeak {
        HazePeak(self.0.saturating_add(1))
    }
}

impl TryFrom<u8> for HazeLevel {
    type Error = &'static str;

    fn try_from(level: u8) -> Result<Self, Self::Error> {
        Self::new(level).ok_or("haze band level must be in 0..=15")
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
