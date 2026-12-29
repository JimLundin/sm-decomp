use enum_map::Enum;
use player::intro_turns::EntryLock;
use serde::{Deserialize, Serialize};
use types::{Set, set_of};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, Serialize, Deserialize)]
pub enum PadAction {
    Left,
    Jump,
    Fire,
    AimUp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PadSample {
    pub held: Set<PadAction>,
    pub pressed: Set<PadAction>,
}

impl PadSample {
    pub(super) fn is_valid(self) -> bool {
        self.pressed
            .members()
            .into_iter()
            .all(|action| self.held.contains(action))
    }

    #[must_use]
    pub fn neutral() -> Self {
        Self {
            held: Set::default(),
            pressed: Set::default(),
        }
    }

    #[must_use]
    pub fn walking_left() -> Self {
        Self {
            held: set_of([PadAction::Left]),
            pressed: Set::default(),
        }
    }

    #[must_use]
    pub fn held_on(self) -> Self {
        Self {
            held: self.held,
            pressed: Set::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct TimelineProgress(pub u32);

impl TimelineProgress {
    pub const START: Self = Self(0);

    #[must_use]
    pub const fn after_turn(self) -> Self {
        Self(self.0.saturating_add(1))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimelinePlace {
    pub progress: TimelineProgress,
    pub last: PadSample,
}

impl TimelinePlace {
    #[must_use]
    pub fn at_start() -> Self {
        Self {
            progress: TimelineProgress::START,
            last: PadSample::neutral(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScenePhase {
    Off,
    Battle(TimelinePlace),
    Approach(TimelinePlace),
    Watch(TimelinePlace),
    BattleLocked,
    Released,
}

impl ScenePhase {
    #[must_use]
    pub const fn entry_lock(self) -> EntryLock {
        match self {
            Self::Off | Self::Battle(_) | Self::Approach(_) | Self::Watch(_) | Self::Released => {
                EntryLock::Unlocked
            }
            Self::BattleLocked => EntryLock::Locked,
        }
    }
}
