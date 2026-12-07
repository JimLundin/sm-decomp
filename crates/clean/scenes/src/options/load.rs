use crate::options::stage::{LoadStep, OptionsItem, OptionsStage};
use render::light::{Progress, ScreenLight};

use crate::options::fade;

pub const fn load(step: LoadStep) -> OptionsStage {
    match step {
        LoadStep::First => OptionsStage::Loading(LoadStep::Second),
        LoadStep::Second => OptionsStage::Brightening(OptionsItem::StartGame),
    }
}

pub const fn brighten(screen: &mut ScreenLight, cursor: OptionsItem) -> OptionsStage {
    match fade::frame(screen, fade::BRIGHTENS) {
        Progress::Going => OptionsStage::Brightening(cursor),
        Progress::Done => OptionsStage::Choosing(cursor),
    }
}
