use crate::options::stage::{OptionsItem, SpecialItem};
use sound::{CueId, EffectOffer};
use types::Set;

use crate::menu::{self, CursorStep, MenuAction};

const OPTIONS: &[OptionsItem] = &[
    OptionsItem::StartGame,
    OptionsItem::EnglishText,
    OptionsItem::JapaneseText,
    OptionsItem::ControllerSettings,
    OptionsItem::SpecialSettings,
];

const SPECIAL: &[SpecialItem] = &[
    SpecialItem::WeaponReset,
    SpecialItem::Moonwalk,
    SpecialItem::End,
];

pub(crate) fn options(
    cursor: OptionsItem,
    actions: Set<MenuAction>,
    sounds: &mut Vec<EffectOffer>,
) -> OptionsItem {
    let Some(direction) = step(actions, sounds) else {
        return cursor;
    };
    menu::neighbour(OPTIONS, cursor, direction)
}

pub(crate) fn special(
    cursor: SpecialItem,
    actions: Set<MenuAction>,
    sounds: &mut Vec<EffectOffer>,
) -> SpecialItem {
    let Some(direction) = step(actions, sounds) else {
        return cursor;
    };
    menu::neighbour(SPECIAL, cursor, direction)
}

fn step(actions: Set<MenuAction>, sounds: &mut Vec<EffectOffer>) -> Option<CursorStep> {
    let step = if actions.contains(MenuAction::Up) {
        CursorStep::Up
    } else if actions.contains(MenuAction::Down) {
        CursorStep::Down
    } else {
        return None;
    };
    sounds.push(EffectOffer::usual(CueId::MenuCursor));
    Some(step)
}
