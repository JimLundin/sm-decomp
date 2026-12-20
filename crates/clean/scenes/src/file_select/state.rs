use crate::file_select::phase::{CopyAndClear, MenuItem, MenuPhase, WayOut};
use render::light::{FadeCount, ScreenLight};
use serde::{Deserialize, Serialize};
use types::file_select::LoadStep;

const MENU_PACE_MOST: u16 = 256;
const REFERENCE_MENU_PACE: u16 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct MenuPace(FadeCount);

impl MenuPace {
    pub const REFERENCE: Self =
        Self::new(REFERENCE_MENU_PACE).expect("the reference pace is in range");

    #[must_use]
    pub const fn new(frames_per_level: u16) -> Option<Self> {
        if frames_per_level > MENU_PACE_MOST {
            return None;
        }
        match frames_per_level.checked_sub(1) {
            Some(wait) => match FadeCount::new(wait) {
                Some(restart) => Some(Self(restart)),
                None => None,
            },
            None => None,
        }
    }

    #[must_use]
    pub const fn restart(self) -> FadeCount {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MenuState {
    pub phase: MenuPhase,
    pub cursor: MenuItem,
    pub copy_and_clear: CopyAndClear,
    pub fade_wait: FadeCount,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FileSelectStage {
    Loading(LoadStep),
    Menu(MenuState),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileSelectState {
    pub stage: FileSelectStage,
    pub screen: ScreenLight,
}

impl FileSelectStage {
    #[must_use]
    pub const fn way_out(self) -> Option<WayOut> {
        if let Self::Menu(MenuState {
            phase: MenuPhase::Out(way_out),
            ..
        }) = self
        {
            return Some(way_out);
        }
        None
    }
}

impl FileSelectState {
    #[must_use]
    pub const fn begin(title_screen: ScreenLight) -> Self {
        Self {
            stage: FileSelectStage::Loading(LoadStep::Step0),
            screen: title_screen,
        }
    }
}
