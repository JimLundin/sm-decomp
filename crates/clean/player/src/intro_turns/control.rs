use types::item_controls::ItemControls;
use types::playback::ScenePhase;
use types::weapons::UpdateMode;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Authority {
    Recorded,
    Locked,
}

impl Authority {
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
