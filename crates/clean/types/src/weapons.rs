use crate::Pair;
use enum_map::Enum;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum UpdateMode {
    CannonAndShots,
    ShotsOnly,
}

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Enum, Serialize, Deserialize,
)]
pub enum FiringDirection {
    Left,
    Right,
    DownLeft,
    DownRight,
    UpLeft,
    UpRight,
    DownFacingLeft,
    DownFacingRight,
    UpFacingLeft,
    UpFacingRight,
}

impl FiringDirection {
    #[must_use]
    pub const fn axes(self) -> Pair<i16> {
        match self {
            Self::DownLeft => Pair { x: -1, y: 1 },
            Self::DownRight => Pair { x: 1, y: 1 },
            Self::DownFacingLeft | Self::DownFacingRight => Pair { x: 0, y: 1 },
            Self::Left => Pair { x: -1, y: 0 },
            Self::Right => Pair { x: 1, y: 0 },
            Self::UpLeft => Pair { x: -1, y: -1 },
            Self::UpRight => Pair { x: 1, y: -1 },
            Self::UpFacingLeft | Self::UpFacingRight => Pair { x: 0, y: -1 },
        }
    }
}
