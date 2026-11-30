use types::intro_entry::{ControlMapChoice, EquipmentChange, IntroEntryState, Presence};
use types::save_files::Ammunition;

use crate::rules::Rules;

pub fn apply(state: &mut IntroEntryState, rules: &Rules, change: EquipmentChange) {
    let Presence::Created { players_map } = state.samus else {
        return;
    };
    state.controls = match change.map {
        ControlMapChoice::Default => rules.default_map,
        ControlMapChoice::PlayersOwn => players_map,
    };
    state.supplies.ammunition[Ammunition::Missiles] = change.missiles;
}
