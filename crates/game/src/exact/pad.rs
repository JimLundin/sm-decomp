//! The controller's pad word, as the console reads it.

use enum_map::EnumMap;
use types::ControllerButton;

/// The bit `button` sets in a pad word.
#[must_use]
pub const fn bit(button: ControllerButton) -> u16 {
    match button {
        ControllerButton::B => 0x8000,
        ControllerButton::Y => 0x4000,
        ControllerButton::Select => 0x2000,
        ControllerButton::Start => 0x1000,
        ControllerButton::Up => 0x0800,
        ControllerButton::Down => 0x0400,
        ControllerButton::Left => 0x0200,
        ControllerButton::Right => 0x0100,
        ControllerButton::A => 0x0080,
        ControllerButton::X => 0x0040,
        ControllerButton::L => 0x0020,
        ControllerButton::R => 0x0010,
    }
}

/// The bits a pad word holds: each of the controller's twelve buttons with the bit it sets.
pub fn bits() -> impl Iterator<Item = (ControllerButton, u16)> {
    EnumMap::from_fn(bit).into_iter()
}
