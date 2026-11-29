//! Spec: `FinishIntroControlTurn`. The recorded controls' authority on a turn, read from the
//! scene phase the recorded pad's own step on this turn starts from, and what it decides.

use types::item_controls::ItemControls;
use types::playback::ScenePhase;
use types::weapons::UpdateMode;

/// Who holds her on a turn: the recorded controls, or nobody while the battle is locked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Authority {
    /// The turn enters under recorded control.
    Recorded,
    /// The turn enters with the battle locked.
    Locked,
}

impl Authority {
    /// Spec: `FinishIntroControlTurn`. The phase the turn begins in decides. Battle, Approach and
    /// Watch play their timeline; Off and Released count as phases that do, though no recorded
    /// turn of hers begins in them. Only Battle Locked locks her. The handoff's turn begins in
    /// Battle and the release turn in Watch, so both still run under recorded control.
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

/// Spec: `FinishIntroControlTurn`. What a turn runs of her item controls and weapons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ControlTurn {
    /// Whether her item controls run. interface-hud reads it to run them or not, and the
    /// caller builds samus-appearance's item-controls input from it and interface-hud's answer.
    pub item_controls: ItemControls,
    /// Whether her weapons update the cannon and its shots, or the shots only.
    pub weapons: UpdateMode,
}

/// Spec: `FinishIntroControlTurn`. Under recorded control her item controls run and her cannon
/// and shots both update; with the battle locked her item controls are skipped and only her
/// shots update.
#[must_use]
pub const fn control_turn(phase: ScenePhase) -> ControlTurn {
    match Authority::of(phase) {
        Authority::Recorded => ControlTurn {
            item_controls: ItemControls::Ran,
            weapons: UpdateMode::CannonAndShots,
        },
        Authority::Locked => ControlTurn {
            item_controls: ItemControls::Skipped,
            weapons: UpdateMode::ShotsOnly,
        },
    }
}
