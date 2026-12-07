use types::options::{DissolveCursor, OptionsStage, Settings, SpecialItem};

use crate::options::buttons::{Actions, MenuAction};
use crate::options::cursor;
use crate::options::dissolve;
use crate::options::frame::MenuSound;

pub fn special_settings(
    cursor: SpecialItem,
    actions: Actions,
    settings: &mut Settings,
    sounds: &mut Vec<MenuSound>,
) -> OptionsStage {
    let cursor = cursor::moved(cursor, actions, sounds);
    let switches = actions[MenuAction::Choose] || actions[MenuAction::Sideways];
    if !actions[MenuAction::Back] && !switches {
        return OptionsStage::Special(cursor);
    }
    sounds.push(MenuSound::Selected);
    if actions[MenuAction::Back] {
        return back_to_options();
    }
    match cursor {
        SpecialItem::WeaponReset => settings.weapon_reset = !settings.weapon_reset,
        SpecialItem::Moonwalk => settings.moonwalk = !settings.moonwalk,
        SpecialItem::End => return back_to_options(),
    }
    OptionsStage::Special(cursor)
}

const fn back_to_options() -> OptionsStage {
    dissolve::start(DissolveCursor::StartGame)
}
