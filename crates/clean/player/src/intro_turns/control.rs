use types::item_controls::ItemControls;
use types::playback::ScenePhase;
use types::weapons::UpdateMode;

/// Who has her controls as a turn enters (`FinishIntroControlTurn`): the recording, or nobody
/// because the battle is locked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Authority {
    Recorded,
    Locked,
}

impl Authority {
    /// Off and Released play as a timeline would, so they enter under recorded control too.
    #[must_use]
    pub const fn of(phase: ScenePhase) -> Self {
        match phase {
            ScenePhase::Off
            | ScenePhase::Battle(_)
            | ScenePhase::Approach(_)
            | ScenePhase::Watch(_)
            | ScenePhase::Released => Self::Recorded,
            ScenePhase::BattleLocked => Self::Locked,
        }
    }
}

/// What a turn's entry decides for her item controls and weapons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ControlTurn {
    pub item_controls: ItemControls,
    pub weapons: UpdateMode,
}

impl ControlTurn {
    #[must_use]
    pub const fn under(authority: Authority) -> Self {
        match authority {
            Authority::Recorded => Self {
                item_controls: ItemControls::Ran,
                weapons: UpdateMode::CannonAndShots,
            },
            Authority::Locked => Self {
                item_controls: ItemControls::Skipped,
                weapons: UpdateMode::ShotsOnly,
            },
        }
    }
}
