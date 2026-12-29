use crate::options::stage::{DissolveCursor, OptionsStage, SpecialItem};
use crate::options::state::OptionsState;
use types::options::Settings;

use crate::menu::MenuAction;
use crate::options::cursor;
use crate::options::dissolve;
use sound::{CueId, EffectOffer};
use types::Set;

pub(crate) fn choose(
    state: OptionsState,
    cursor: SpecialItem,
    actions: Set<MenuAction>,
    sounds: &mut Vec<EffectOffer>,
) -> OptionsState {
    let moved = cursor::special(cursor, actions, sounds);
    let switches = actions.contains(MenuAction::Choose) || actions.contains(MenuAction::Sideways);
    let displayed = OptionsStage::Special(moved);
    if !actions.contains(MenuAction::Back) && !switches {
        OptionsState {
            stage: displayed,
            ..state
        }
    } else {
        sounds.push(EffectOffer::usual(CueId::MenuSelected));
        if actions.contains(MenuAction::Back) {
            back_to_options(state)
        } else {
            selected(state, moved)
        }
    }
}

const fn selected(state: OptionsState, moved: SpecialItem) -> OptionsState {
    let displayed = OptionsStage::Special(moved);
    let settings = state.settings;
    match moved {
        SpecialItem::WeaponReset => OptionsState {
            stage: displayed,
            settings: Settings {
                weapon_reset: settings.weapon_reset.switched(),
                ..settings
            },
            ..state
        },
        SpecialItem::Moonwalk => OptionsState {
            stage: displayed,
            settings: Settings {
                moonwalk: settings.moonwalk.switched(),
                ..settings
            },
            ..state
        },
        SpecialItem::End => back_to_options(state),
    }
}

const fn back_to_options(state: OptionsState) -> OptionsState {
    OptionsState {
        stage: dissolve::start(DissolveCursor::StartGame),
        ..state
    }
}
