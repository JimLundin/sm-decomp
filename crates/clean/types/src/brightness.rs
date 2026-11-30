use serde::{Deserialize, Serialize};

const FULLEST: u8 = 15;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct Level(u8);

impl Level {
    pub const BLACK: Self = Self(0);
    pub const FULL: Self = Self(FULLEST);

    #[must_use]
    pub const fn new(level: u8) -> Option<Self> {
        if level <= FULLEST {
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
    pub fn darker(self) -> Option<Self> {
        self.0.checked_sub(1).map(Self)
    }

    #[must_use]
    pub fn brighter(self) -> Option<Self> {
        self.0.checked_add(1).and_then(Self::new)
    }
}

impl TryFrom<u8> for Level {
    type Error = &'static str;

    fn try_from(level: u8) -> Result<Self, Self::Error> {
        Self::new(level).ok_or("brightness level must be 0 to 15")
    }
}

impl From<Level> for u8 {
    fn from(level: Level) -> Self {
        level.get()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Blanking {
    Blanked,
    Shown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Brightness {
    pub level: Level,
    pub blanking: Blanking,
}

impl Brightness {
    pub const FULLY_UP: Self = Self::shown(Level::FULL);
    pub const DARK: Self = Self {
        level: Level::BLACK,
        blanking: Blanking::Blanked,
    };

    #[must_use]
    pub const fn shown(level: Level) -> Self {
        Self {
            level,
            blanking: Blanking::Shown,
        }
    }
}
