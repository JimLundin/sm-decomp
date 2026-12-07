use crate::options::stage::{OptionsItem, SpecialItem};
use types::Set;

use crate::menu::{self, CursorStep, MenuAction, MenuSound};

pub trait CursorRing: Copy + PartialEq + 'static {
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

pub fn moved<I: CursorRing>(cursor: I, actions: Set<MenuAction>, sounds: &mut Vec<MenuSound>) -> I {
    let step = if actions[MenuAction::Up] {
        CursorStep::Up
    } else if actions[MenuAction::Down] {
        CursorStep::Down
    } else {
        return cursor;
    };
    sounds.push(MenuSound::CursorMoved);
    menu::neighbour(I::TOP_TO_BOTTOM, cursor, step)
}
