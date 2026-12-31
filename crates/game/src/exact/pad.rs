use enum_map::EnumMap;
use types::{ControllerButton, Set};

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

pub fn bits() -> enum_map::IntoIter<ControllerButton, u16> {
    EnumMap::from_fn(bit).into_iter()
}

#[must_use]
pub fn decode(word: u16) -> Option<Set<ControllerButton>> {
    let buttons = Set::from_fn(|button| word & bit(button) != 0);
    let known = buttons
        .members()
        .fold(0, |value, button| value | bit(button));
    if known == word { Some(buttons) } else { None }
}

pub(super) const fn single_button(value: u16) -> Option<ControllerButton> {
    match value {
        0x8000 => Some(ControllerButton::B),
        0x4000 => Some(ControllerButton::Y),
        0x2000 => Some(ControllerButton::Select),
        0x1000 => Some(ControllerButton::Start),
        0x0800 => Some(ControllerButton::Up),
        0x0400 => Some(ControllerButton::Down),
        0x0200 => Some(ControllerButton::Left),
        0x0100 => Some(ControllerButton::Right),
        0x0080 => Some(ControllerButton::A),
        0x0040 => Some(ControllerButton::X),
        0x0020 => Some(ControllerButton::L),
        0x0010 => Some(ControllerButton::R),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
