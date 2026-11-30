use types::file_select::{HelmetTurn, MenuPace};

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
}
