use types::item_controls::ItemControls;
use types::playback::ScenePhase;
use types::weapons::UpdateMode;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum EntryLock {
    Unlocked,
    Locked,
}

impl EntryLock {
    pub(super) const fn of(phase: ScenePhase) -> Self {
        match phase {
            ScenePhase::Off
            | ScenePhase::Battle(_)
            | ScenePhase::Approach(_)
            | ScenePhase::Watch(_)
            | ScenePhase::Released => Self::Unlocked,
            ScenePhase::BattleLocked => Self::Locked,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ControlTurn {
    pub item_controls: ItemControls,
    pub weapons: UpdateMode,
}

impl ControlTurn {
    pub(super) const fn under(lock: EntryLock) -> Self {
        match lock {
            EntryLock::Unlocked => Self {
                item_controls: ItemControls::Ran,
                weapons: UpdateMode::CannonAndShots,
            },
            EntryLock::Locked => Self {
                item_controls: ItemControls::Skipped,
                weapons: UpdateMode::ShotsOnly,
            },
        }
    }
}
