use crate::options::stage::{DissolveCursor, OptionsStage, SpecialItem};
use types::options::Settings;

use crate::menu::MenuAction;
use crate::options::cursor;
use crate::options::dissolve;
use sound::{CueId, EffectOffer};
use types::Set;

pub(crate) fn special_settings(
    cursor: SpecialItem,
    actions: Set<MenuAction>,
    settings: &mut Settings,
    sounds: &mut Vec<EffectOffer>,
) -> OptionsStage {
    let moved = cursor::special(cursor, actions, sounds);
    let switches = actions.contains(MenuAction::Choose) || actions.contains(MenuAction::Sideways);
    if !actions.contains(MenuAction::Back) && !switches {
        return OptionsStage::Special(moved);
    }
    sounds.push(EffectOffer::usual(CueId::MenuSelected));
    if actions.contains(MenuAction::Back) {
        return back_to_options();
    }
    match moved {
        SpecialItem::WeaponReset => settings.weapon_reset = settings.weapon_reset.switched(),
        SpecialItem::Moonwalk => settings.moonwalk = settings.moonwalk.switched(),
        SpecialItem::End => return back_to_options(),
    }
    OptionsStage::Special(moved)
}

const fn back_to_options() -> OptionsStage {
    dissolve::start(DissolveCursor::StartGame)
}
