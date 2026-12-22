use crate::options::stage::{OptionsItem, SpecialItem};
use sound::{CueId, EffectOffer};
use types::Set;

use crate::menu::{self, CursorStep, MenuAction};

pub(crate) trait CursorRing: Copy + PartialEq + 'static {
    const TOP_TO_BOTTOM: &'static [Self];
}

impl CursorRing for OptionsItem {
    const TOP_TO_BOTTOM: &'static [Self] = &[
        Self::StartGame,
        Self::EnglishText,
        Self::JapaneseText,
        Self::ControllerSettings,
        Self::SpecialSettings,
    ];
}

impl CursorRing for SpecialItem {
    const TOP_TO_BOTTOM: &'static [Self] = &[Self::WeaponReset, Self::Moonwalk, Self::End];
}

pub(crate) fn moved<I: CursorRing>(
    cursor: I,
    actions: Set<MenuAction>,
    sounds: &mut Vec<EffectOffer>,
) -> I {
    let step = if actions.contains(MenuAction::Up) {
        CursorStep::Up
    } else if actions.contains(MenuAction::Down) {
        CursorStep::Down
    } else {
        return cursor;
    };
    sounds.push(EffectOffer::usual(CueId::MenuCursor));
    menu::neighbour(I::TOP_TO_BOTTOM, cursor, step)
}
