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

impl IntroEntryState {
    pub(crate) const fn create_for(&mut self, change: EquipmentChange) -> Option<Creation> {
        match (change.map, self.samus) {
            (ControlMapChoice::Default, Presence::Waiting { energy }) => {
                self.samus = Presence::Created {
                    players_map: self.controls,
                };
                Some(Creation { energy })
            }
            (ControlMapChoice::PlayersOwn, _) | (_, Presence::Created { .. }) => None,
        }
    }
}
