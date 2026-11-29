//! The numbers the model reads, whose reference profile holds the spec's vanilla values.

use types::save_files::{self, ControlBindings};

/// The adjustable values of the domain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    /// Spec: `IntroLendsHerEquipment`. The control map the lend puts in use.
    pub default_map: ControlBindings,
}

impl Rules {
    /// The vanilla game: the intro lends the default control map, the one a new file holds.
    #[must_use]
    pub fn reference() -> Self {
        Self {
            default_map: save_files::default_controls(),
        }
    }
}
