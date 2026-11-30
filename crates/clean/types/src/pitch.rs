use serde::{Deserialize, Serialize};
const MUSIC_MIN: u8 = 19;
const MUSIC_MAX: u8 = 51;
const EFFECT_MAX: u8 = 71;
#[derive(Deserialize)]
#[serde(rename = "MusicalPitch")]
struct SavedMusicalPitch(u8);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "SavedMusicalPitch")]
pub struct MusicalPitch(u8);

impl TryFrom<SavedMusicalPitch> for MusicalPitch {
    type Error = &'static str;

    fn try_from(saved: SavedMusicalPitch) -> Result<Self, Self::Error> {
        Self::new(saved.0).ok_or("musical pitch must be in 19..=51 semitones")
    }
}

impl MusicalPitch {
    #[must_use]
    pub const fn new(value: u8) -> Option<Self> {
        if value >= MUSIC_MIN && value <= MUSIC_MAX {
            Some(Self(value))
        } else {
            None
        }
    }
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }
}
#[derive(Deserialize)]
#[serde(rename = "EffectPitch")]
struct SavedEffectPitch(u8);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "SavedEffectPitch")]
pub struct EffectPitch(u8);

impl TryFrom<SavedEffectPitch> for EffectPitch {
    type Error = &'static str;

    fn try_from(saved: SavedEffectPitch) -> Result<Self, Self::Error> {
        Self::new(saved.0).ok_or("effect pitch must be in 0..=71 semitones")
    }
}

impl EffectPitch {
    #[must_use]
    pub const fn new(value: u8) -> Option<Self> {
        if value <= EFFECT_MAX {
            Some(Self(value))
        } else {
            None
        }
    }
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }
    pub const PRENOTE: Self = Self(0);
    #[must_use]
    pub fn carry(self, value: u8) -> Self {
        Self(self.0.saturating_add(value).min(EFFECT_MAX))
    }
}
