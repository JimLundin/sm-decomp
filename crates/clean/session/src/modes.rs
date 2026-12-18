use serde::Deserialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunningTurn {
    Movement,
    MiniMap,
    Appearance,
    Camera,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(from = "bool")]
pub enum EarlyMiniMap {
    Absent,
    Present,
}

impl From<bool> for EarlyMiniMap {
    fn from(present: bool) -> Self {
        if present { Self::Present } else { Self::Absent }
    }
}

#[must_use]
pub const fn running_frame(early_mini_map: EarlyMiniMap) -> &'static [RunningTurn] {
    match early_mini_map {
        EarlyMiniMap::Present => &[
            RunningTurn::Movement,
            RunningTurn::MiniMap,
            RunningTurn::Appearance,
            RunningTurn::Camera,
        ],
        EarlyMiniMap::Absent => &[
            RunningTurn::Movement,
            RunningTurn::Appearance,
            RunningTurn::Camera,
        ],
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkStart {
    Continues,
    Began,
}

impl From<bool> for WorkStart {
    fn from(began: bool) -> Self {
        if began { Self::Began } else { Self::Continues }
    }
}

impl WorkStart {
    #[must_use]
    pub const fn began(self) -> bool {
        matches!(self, Self::Began)
    }
}
