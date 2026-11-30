use types::light::ScreenLight;
use types::options::{LoadStep, OptionsItem, OptionsStage};

use crate::fade::{self, Fade};

pub const fn load(step: LoadStep) -> OptionsStage {
    match step {
        LoadStep::First => OptionsStage::Loading(LoadStep::Second),
        LoadStep::Second => OptionsStage::Brightening(OptionsItem::StartGame),
    }
}

pub fn brighten(screen: &mut ScreenLight, cursor: OptionsItem) -> OptionsStage {
    match fade::brighten(screen) {
        Fade::Partway => OptionsStage::Brightening(cursor),
        Fade::Ended => OptionsStage::Choosing(cursor),
    }
}
