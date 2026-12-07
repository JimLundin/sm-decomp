use types::save_files::{self, ControlBindings};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    pub default_map: ControlBindings,
}

impl Rules {
    #[must_use]
    pub fn reference() -> Self {
        Self {
            default_map: save_files::default_controls(),
        }
    }
}
