use types::options::{
    DissolveCursor, FileBegins, Language, OptionsItem, OptionsStage, Settings, WayOut,
};

use crate::options::buttons::{Actions, MenuAction};
use crate::options::cursor;
use crate::options::dissolve;
use crate::options::frame::MenuSound;

pub fn choose(
    cursor: OptionsItem,
    actions: Actions,
    begins: FileBegins,
    settings: &mut Settings,
    sounds: &mut Vec<MenuSound>,
) -> OptionsStage {
    let cursor = cursor::moved(cursor, actions, sounds);
    if actions[MenuAction::Back] {
        return OptionsStage::Returning(cursor);
    }
    if !actions[MenuAction::Choose] {
        return OptionsStage::Choosing(cursor);
    }
    sounds.push(MenuSound::Selected);
    match cursor {
        OptionsItem::StartGame => start_game(begins),
        OptionsItem::EnglishText | OptionsItem::JapaneseText => switch_language(settings),
        OptionsItem::ControllerSettings => dissolve::start(DissolveCursor::ControllerSettings),
        OptionsItem::SpecialSettings => dissolve::start(DissolveCursor::SpecialSettings),
    }
}

const fn start_game(begins: FileBegins) -> OptionsStage {
    match begins {
        FileBegins::Intro | FileBegins::Escape | FileBegins::CeresArrival => {
            OptionsStage::Leaving {
                cursor: OptionsItem::StartGame,
                begins,
            }
        }
        FileBegins::InPlay => OptionsStage::HandedOn(WayOut::PlayContinues),
    }
}

const fn switch_language(settings: &mut Settings) -> OptionsStage {
    settings.language = match settings.language {
        Language::English => Language::Japanese,
        Language::Japanese => Language::English,
    };
    OptionsStage::Choosing(OptionsItem::StartGame)
}
