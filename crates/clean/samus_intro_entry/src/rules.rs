//! The numbers the model reads, whose reference profile holds the spec's vanilla values.

use enum_map::EnumMap;
use types::save_files::{Control, ControlBindings, PadButton};

/// The adjustable values of the domain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    /// Spec: `IntroLendsHerEquipment`. The control map the lend puts in use.
    pub default_map: ControlBindings,
}

impl Rules {
    /// The vanilla game: the intro's default control map.
    #[must_use]
    pub fn reference() -> Self {
        Self {
            default_map: EnumMap::from_fn(default_button),
        }
    }
}

/// Spec: `IntroLendsHerEquipment`. The intro's default button for each action.
const fn default_button(control: Control) -> PadButton {
    match control {
        Control::Shoot => PadButton::X,
        Control::Jump => PadButton::A,
        Control::Run => PadButton::B,
        Control::ItemCancel => PadButton::Y,
        Control::ItemSelect => PadButton::Select,
        Control::AimDown => PadButton::L,
        Control::AimUp => PadButton::R,
    }
}
