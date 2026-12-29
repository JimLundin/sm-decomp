use crate::intro_entry::state::{
    ControlMapChoice, EquipmentChange, IntroEntryState, Presence, Supplies,
};
use types::supplies::{Ammo, Stock};

use crate::intro_entry::rules::IntroEntryRules;

impl IntroEntryState {
    pub(crate) fn lend(&mut self, rules: &IntroEntryRules, change: EquipmentChange) {
        if let Presence::Created { players_map } = self.samus {
            self.controls = match change.map {
                ControlMapChoice::Default => rules.default_map,
                ControlMapChoice::PlayersOwn => players_map,
            };
            self.supplies = with_missiles(self.supplies, change.missiles);
        }
    }
}

fn with_missiles(supplies: Supplies, missiles: Stock) -> Supplies {
    Supplies {
        ammunition: supplies.ammunition.map(|ammo, stock| match ammo {
            Ammo::Missiles => missiles,
            Ammo::SuperMissiles | Ammo::PowerBombs => stock,
        }),
        ..supplies
    }
}
