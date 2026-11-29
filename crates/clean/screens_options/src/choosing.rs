//! Spec: `OptionsCursor`, `OptionsChoice`. The lit menu: the cursor moves first, then B goes back
//! to file select, or A or Start acts on the item the cursor is now on.

use types::options::{
    DissolveCursor, FileBegins, Language, OptionsItem, OptionsStage, Settings, WayOut,
};

use crate::buttons::{Actions, MenuAction};
use crate::cursor;
use crate::dissolve;
use crate::frame::MenuSound;

/// Spec: `OptionsCursor`, `OptionsChoice`. One finished frame of the lit menu. B wins over A and
/// Start; a choice asks for `Selected`.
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

/// Spec: `OptionsChoice`. Start game: a file that begins with the intro, the escape or the
/// arrival at Ceres leaves through the dark, keeping how it begins, the cursor still on start
/// game; one that goes straight on in play hands on at once.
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

/// Spec: `OptionsChoice`. English or Japanese text: the language switched to the other one,
/// whichever of the two items is chosen, and the cursor back on start game.
const fn switch_language(settings: &mut Settings) -> OptionsStage {
    settings.language = match settings.language {
        Language::English => Language::Japanese,
        Language::Japanese => Language::English,
    };
    OptionsStage::Choosing(OptionsItem::StartGame)
}
