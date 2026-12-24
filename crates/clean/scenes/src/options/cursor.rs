use crate::options::stage::{OptionsItem, SpecialItem};
use sound::{CueId, EffectOffer};
use types::Set;

use crate::menu::{self, CursorStep, MenuAction};

struct CursorMove {
    action: MenuAction,
    direction: CursorStep,
}

const CURSOR_PRIORITY: &[CursorMove] = &[
    CursorMove {
        action: MenuAction::Up,
        direction: CursorStep::Up,
    },
    CursorMove {
        action: MenuAction::Down,
        direction: CursorStep::Down,
    },
];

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
    let movement = CURSOR_PRIORITY
        .iter()
        .find(|movement| actions.contains(movement.action))?;
    sounds.push(EffectOffer::usual(CueId::MenuCursor));
    Some(movement.direction)
}
