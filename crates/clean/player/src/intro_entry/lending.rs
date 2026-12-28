use crate::intro_entry::state::{ControlMapChoice, EquipmentChange, IntroEntryState, Presence};
use types::supplies::Ammo;

use crate::intro_entry::rules::IntroEntryRules;

impl IntroEntryState {
    pub(crate) fn lend(&mut self, rules: &IntroEntryRules, change: EquipmentChange) {
        if let Presence::Created { players_map } = self.samus {
            self.controls = match change.map {
                ControlMapChoice::Default => rules.default_map,
                ControlMapChoice::PlayersOwn => players_map,
            };
            self.supplies.ammunition[Ammo::Missiles] = change.missiles;
        }
    }
}
