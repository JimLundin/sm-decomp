use crate::file_select::state::MenuPace;
use render::light::{AtEnd, Due, FadeRow, Levels, Pace, Way};
use types::file_select::HelmetTurn;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
        FadeRow {
            way: Way::Brighten,
            step: Levels::ONE,
            pace: Pace {
                restart: self.menu_pace.restart(),
                due: Due::AtZero,
            },
            at_end: AtEnd::SettlesKeepingCount,
        }
    }

    pub(crate) const fn menu_dims(self) -> FadeRow {
        FadeRow {
            way: Way::Darken,
            ..self.menu_brightens()
        }
    }
}
