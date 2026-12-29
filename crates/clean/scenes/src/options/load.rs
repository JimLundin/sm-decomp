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

impl OptionsState {
    pub const fn end_load_work(&mut self) -> LoadWorkEnd {
        match self.stage {
            OptionsStage::Loading(step @ LoadStep::Second) => {
                self.stage = load(step);
                LoadWorkEnd::Ended
            }
            OptionsStage::Loading(LoadStep::First)
            | OptionsStage::Brightening(_)
            | OptionsStage::Choosing(_)
            | OptionsStage::Special(_)
            | OptionsStage::DissolvingOut(_)
            | OptionsStage::DissolvingIn(_)
            | OptionsStage::Leaving { .. }
            | OptionsStage::Returning(_)
            | OptionsStage::HandedOn(_) => LoadWorkEnd::NoWork,
        }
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
