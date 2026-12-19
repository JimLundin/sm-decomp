use types::item_controls::ItemControls;
use types::weapons::UpdateMode;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryLock {
    Unlocked,
    Locked,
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
