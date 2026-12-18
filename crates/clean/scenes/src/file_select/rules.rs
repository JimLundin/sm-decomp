use crate::fading::FadeBothWays;
use crate::file_select::phase::HelmetTurn;
use crate::file_select::state::MenuPace;
use render::light::{AtEnd, Due, FadeRow, Levels, Pace};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Rules {
    pub menu_pace: MenuPace,
    pub helmet_turn: HelmetTurn,
}

impl Rules {
    pub const REFERENCE: Self = Self {
        menu_pace: MenuPace::REFERENCE,
        helmet_turn: HelmetTurn::REFERENCE,
    };

    pub(crate) const fn menu_brightens(self) -> FadeRow {
        self.menu_fade().brightens()
    }

    pub(crate) const fn menu_dims(self) -> FadeRow {
        self.menu_fade().darkens()
    }

    const fn menu_fade(self) -> FadeBothWays {
        FadeBothWays {
            step: Levels::ONE,
            pace: Pace {
                restart: self.menu_pace.restart(),
                due: Due::AtZero,
            },
            at_end: AtEnd::SettlesKeepingCount,
        }
    }
}
