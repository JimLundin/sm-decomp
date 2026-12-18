use enum_map::Enum;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stage {
    Calm,
    Escape,
    Getaway,
}

impl Stage {
    #[must_use]
    pub const fn ridley_has_fled(self) -> bool {
        match self {
            Self::Calm => false,
            Self::Escape | Self::Getaway => true,
        }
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
pub struct Shake {
    pub strength: u16,
    pub length: u16,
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
