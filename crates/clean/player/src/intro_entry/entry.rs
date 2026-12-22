use crate::intro_entry::state::{
    ControlMapChoice, Creation, EquipmentChange, IntroEntryState, IntroFile, Presence,
};

#[must_use]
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

pub(crate) const fn create_for(
    state: &mut IntroEntryState,
    change: EquipmentChange,
) -> Option<Creation> {
    let (ControlMapChoice::Default, Presence::Waiting { energy }) = (change.map, state.samus)
    else {
        return None;
    };
    state.samus = Presence::Created {
        players_map: state.controls,
    };
    Some(Creation { energy })
}
