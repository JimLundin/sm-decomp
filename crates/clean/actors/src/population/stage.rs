use enum_map::Enum;
use serde::{Deserialize, Serialize};
use types::quake::QuakeSize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stage {
    Calm,
    Escape,
    Getaway,
}

impl Stage {
    #[must_use]
    pub const fn has_ridley_fled(self) -> bool {
        matches!(self, Self::Escape | Self::Getaway)
    }

    #[must_use]
    pub const fn door_colours(self) -> ColourSet {
        match self {
            Self::Calm => ColourSet::Calm,
            Self::Escape | Self::Getaway => ColourSet::Escape,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, Deserialize, serde::Serialize)]
pub enum ColourSet {
    Calm,
    Escape,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum DoorOwner {
    Doors,
    HisDoor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DoorColours {
    pub colours: ColourSet,
    pub over: DoorOwner,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(into = "ShakeIdentity")]
pub struct Shake {
    pub strength: QuakeSize,
    pub length: u16,
}

#[derive(Serialize)]
struct ShakeIdentity {
    strength: u16,
    length: u16,
}

impl From<Shake> for ShakeIdentity {
    fn from(shake: Shake) -> Self {
        Self {
            strength: u16::from(shake.strength.pixels()),
            length: shake.length,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShakeLayers {
    Back,
    Whole,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShakeMotion {
    Diagonal,
    Sideways,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShakeStart {
    pub shake: Shake,
    pub layers: ShakeLayers,
    pub motion: ShakeMotion,
}
