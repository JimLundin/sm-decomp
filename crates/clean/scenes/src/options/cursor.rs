use types::options::{OptionsItem, SpecialItem};

use crate::options::buttons::{Actions, MenuAction};
use crate::options::frame::MenuSound;

pub trait Ring: Copy {
    fn above(self) -> Self;
    fn below(self) -> Self;
}

impl Ring for OptionsItem {
    fn above(self) -> Self {
        match self {
            Self::StartGame => Self::SpecialSettings,
            Self::EnglishText => Self::StartGame,
            Self::JapaneseText => Self::EnglishText,
            Self::ControllerSettings => Self::JapaneseText,
            Self::SpecialSettings => Self::ControllerSettings,
        }
    }

    fn below(self) -> Self {
        match self {
            Self::StartGame => Self::EnglishText,
            Self::EnglishText => Self::JapaneseText,
            Self::JapaneseText => Self::ControllerSettings,
            Self::ControllerSettings => Self::SpecialSettings,
            Self::SpecialSettings => Self::StartGame,
        }
    }
}

impl Ring for SpecialItem {
    fn above(self) -> Self {
        match self {
            Self::WeaponReset => Self::End,
            Self::Moonwalk => Self::WeaponReset,
            Self::End => Self::Moonwalk,
        }
    }

    fn below(self) -> Self {
        match self {
            Self::WeaponReset => Self::Moonwalk,
            Self::Moonwalk => Self::End,
            Self::End => Self::WeaponReset,
        }
    }
}

pub fn moved<I: Ring>(cursor: I, actions: Actions, sounds: &mut Vec<MenuSound>) -> I {
    let moved = if actions[MenuAction::Up] {
        cursor.above()
    } else if actions[MenuAction::Down] {
        cursor.below()
    } else {
        return cursor;
    };
    sounds.push(MenuSound::CursorMoved);
    moved
}
