use crate::options::stage::{LoadStep, OptionsStage};
use render::light::ScreenLight;
use serde::{Deserialize, Serialize};
use types::options::Settings;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OptionsState {
    pub stage: OptionsStage,
    pub screen: ScreenLight,
    pub settings: Settings,
}

impl OptionsState {
    pub const FIRST_STAGE: OptionsStage = OptionsStage::Loading(LoadStep::First);

    #[must_use]
    pub const fn begin(settings: Settings) -> Self {
        Self {
            stage: Self::FIRST_STAGE,
            screen: ScreenLight::BLACK,
            settings,
        }
    }
}
