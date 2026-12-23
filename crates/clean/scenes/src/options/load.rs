use crate::options::stage::{LoadStep, OptionsItem, OptionsStage};
use render::light::Progress;

use crate::options::fade;
use crate::options::state::OptionsState;
use serde::Deserialize;

pub(crate) const fn load(step: LoadStep) -> OptionsStage {
    match step {
        LoadStep::First => OptionsStage::Loading(LoadStep::Second),
        LoadStep::Second => OptionsStage::Brightening(OptionsItem::StartGame),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum LoadWorkEnd {
    NoWork,
    Ended,
}

pub const fn end_load_work(state: &mut OptionsState) -> LoadWorkEnd {
    if let OptionsStage::Loading(step @ LoadStep::Second) = state.stage {
        state.stage = load(step);
        LoadWorkEnd::Ended
    } else {
        LoadWorkEnd::NoWork
    }
}

pub(crate) const fn brighten(state: OptionsState, cursor: OptionsItem) -> OptionsState {
    let faded = fade::frame(state.screen, fade::BRIGHTENS);
    OptionsState {
        screen: faded.light,
        stage: match faded.progress {
            Progress::Going => OptionsStage::Brightening(cursor),
            Progress::Done => OptionsStage::Choosing(cursor),
        },
        ..state
    }
}
