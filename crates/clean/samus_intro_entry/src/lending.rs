//! Spec: `IntroLendsHerEquipment`. The played scenes use the lent missiles and the default
//! controls, and the player's controls come back when the intro ends.

use types::intro_entry::{ControlMapChoice, EquipmentChange, IntroEntryState, Presence};
use types::save_files::Ammunition;

use crate::rules::Rules;

/// Applies a change once she exists: the lend puts the default map in use, the return puts the
/// player's kept map back, and either sets her missile count and capacity to the change's. The
/// rest of her State is kept. A return before she exists is outside the spec's rules (the intro
/// always lends first) and changes nothing.
pub fn apply(state: &mut IntroEntryState, rules: &Rules, change: EquipmentChange) {
    let Presence::Created(samus) = &state.samus else {
        return;
    };
    state.controls = match change.map {
        ControlMapChoice::Default => rules.default_map,
        ControlMapChoice::PlayersOwn => samus.players_controls,
    };
    state.supplies.ammunition[Ammunition::Missiles] = change.missiles;
}
