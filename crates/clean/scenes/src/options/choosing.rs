use crate::options::stage::{DissolveCursor, OptionsItem, OptionsStage, WayOut};
use crate::options::state::OptionsState;
use types::options::{FileBegins, Language};

use crate::menu::MenuAction;
use crate::options::cursor;
use crate::options::dissolve;
use sound::{CueId, EffectOffer};
use types::Set;

pub(crate) struct Choice {
    pub cursor: OptionsItem,
    pub actions: Set<MenuAction>,
    pub begins: FileBegins,
}

pub(crate) fn choose(
    state: OptionsState,
    Choice {
        cursor,
        actions,
        begins,
    }: Choice,
    sounds: &mut Vec<EffectOffer>,
) -> OptionsState {
    let moved = cursor::options(cursor, actions, sounds);
    if actions.contains(MenuAction::Back) {
        OptionsState {
            stage: OptionsStage::Returning(moved),
            ..state
        }
    } else if !actions.contains(MenuAction::Choose) {
        OptionsState {
            stage: OptionsStage::Choosing(moved),
            ..state
        }
    } else {
        sounds.push(EffectOffer::usual(CueId::MenuSelected));
        selected(state, moved, begins)
    }
}

const fn selected(state: OptionsState, item: OptionsItem, begins: FileBegins) -> OptionsState {
    match item {
        OptionsItem::StartGame => OptionsState {
            stage: start_game(begins),
            ..state
        },
        OptionsItem::EnglishText | OptionsItem::JapaneseText => switch_language(state),
        OptionsItem::ControllerSettings => OptionsState {
            stage: dissolve::start(DissolveCursor::ControllerSettings),
            ..state
        },
        OptionsItem::SpecialSettings => OptionsState {
            stage: dissolve::start(DissolveCursor::SpecialSettings),
            ..state
        },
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

const fn switch_language(state: OptionsState) -> OptionsState {
    let settings = state.settings;
    let language = match settings.language {
        Language::English => Language::Japanese,
        Language::Japanese => Language::English,
    };
    OptionsState {
        stage: OptionsStage::Choosing(OptionsItem::StartGame),
        settings: types::options::Settings {
            language,
            ..settings
        },
        ..state
    }
}
