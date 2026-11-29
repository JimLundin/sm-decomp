//! Spec: `SamusEntersTheIntro`. The file readies her supplies, controls and settings while the
//! opening still hides her, and the intro's lend creates her.

use types::intro_entry::{
    ControlMapChoice, Creation, EquipmentChange, IntroEntryState, IntroFile, Presence,
};

/// The file arrives: her supplies, control map and settings become the file's, and she waits
/// with the file's whole energy.
pub const fn readied_from(file: IntroFile) -> IntroEntryState {
    IntroEntryState {
        supplies: file.supplies,
        settings: file.settings,
        controls: file.controls,
        samus: Presence::Waiting {
            energy: file.energy,
        },
    }
}

/// A lend that finds her waiting creates her: the control map in use is kept as the player's,
/// and her creation is reported with the energy she waited with, the one field that differs
/// between creations. This is the only way she is created; any other change creates nothing.
pub const fn create_for(state: &mut IntroEntryState, change: EquipmentChange) -> Option<Creation> {
    let (ControlMapChoice::Default, Presence::Waiting { energy }) = (change.map, state.samus)
    else {
        return None;
    };
    state.samus = Presence::Created {
        players_map: state.controls,
    };
    Some(Creation { energy })
}
