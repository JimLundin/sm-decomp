use crate::options::stage::{DissolveCursor, OptionsItem, OptionsStage, WayOut};
use crate::options::state::OptionsState;
use types::options::{FileBegins, Language, Settings};

use crate::menu::MenuAction;
use crate::options::cursor;
use crate::options::dissolve;
use sound::{CueId, EffectOffer};
use types::Set;

pub(crate) fn choose(
    state: &mut OptionsState,
    actions: Set<MenuAction>,
    begins: FileBegins,
    sounds: &mut Vec<EffectOffer>,
) -> OptionsStage {
    let OptionsStage::Choosing(cursor) = state.stage else {
        return state.stage;
    };
    let moved = cursor::options(cursor, actions, sounds);
    if actions.contains(MenuAction::Back) {
        return OptionsStage::Returning(moved);
    }
    if !actions.contains(MenuAction::Choose) {
        return OptionsStage::Choosing(moved);
    }
    sounds.push(EffectOffer::usual(CueId::MenuSelected));
    match moved {
        OptionsItem::StartGame => start_game(begins),
        OptionsItem::EnglishText | OptionsItem::JapaneseText => {
            switch_language(&mut state.settings)
        }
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
