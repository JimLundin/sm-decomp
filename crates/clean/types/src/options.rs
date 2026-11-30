use serde::{Deserialize, Serialize};

use crate::light::ScreenLight;

const LARGEST_BLOCK_SIZE: u16 = 15;

bounded_quantity! {
    pub struct BlockSize(Bounded<u8, 0, LARGEST_BLOCK_SIZE>) as u8;
}

bounded_end_steps! {
    impl BlockSize {
        pub const SMALLEST = LOWEST;
        pub const LARGEST = HIGHEST;
        pub fn grown = ONE_ABOVE;
        pub fn shrunk = ONE_BELOW;
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    #[default]
    English,
    Japanese,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub language: Language,
    pub weapon_reset: bool,
    pub moonwalk: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OptionsItem {
    StartGame,
    EnglishText,
    JapaneseText,
    ControllerSettings,
    SpecialSettings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpecialItem {
    WeaponReset,
    Moonwalk,
    End,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DissolveCursor {
    StartGame,
    ControllerSettings,
    SpecialSettings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dissolving {
    pub cursor: DissolveCursor,
    pub blocks: BlockSize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LoadStep {
    First,
    Second,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FileBegins {
    Intro,
    Escape,
    CeresArrival,
    InPlay,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WayOut {
    IntroBegins,
    EscapeBegins,
    CeresBegins,
    PlayContinues,
    FileSelectAgain,
    ControlsBegin,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OptionsStage {
    Loading(LoadStep),
    Brightening(OptionsItem),
    Choosing(OptionsItem),
    Special(SpecialItem),
    DissolvingOut(Dissolving),
    DissolvingIn(Dissolving),
    Leaving {
        cursor: OptionsItem,
        begins: FileBegins,
    },
    Returning(OptionsItem),
    HandedOn(WayOut),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OptionsState {
    pub stage: OptionsStage,
    pub screen: ScreenLight,
    pub settings: Settings,
}

impl OptionsState {
    #[must_use]
    pub const fn begin(settings: Settings) -> Self {
        Self {
            stage: OptionsStage::Loading(LoadStep::First),
            screen: ScreenLight::BLACK,
            settings,
        }
    }
}

#[cfg(test)]
mod tests;
