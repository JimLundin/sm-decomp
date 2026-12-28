use crate::intro_entry::state::{ControlMapChoice, EquipmentChange, IntroEntryState, Presence};
use types::supplies::Ammo;

use crate::intro_entry::rules::IntroEntryRules;

pub(crate) fn apply(state: &mut IntroEntryState, rules: &IntroEntryRules, change: EquipmentChange) {
    if let Presence::Created { players_map } = state.samus {
        state.controls = match change.map {
            ControlMapChoice::Default => rules.default_map,
            ControlMapChoice::PlayersOwn => players_map,
        };
        state.supplies.ammunition[Ammo::Missiles] = change.missiles;
    }
}
