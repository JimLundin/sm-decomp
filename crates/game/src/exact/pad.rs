use enum_map::EnumMap;
use types::ControllerButton;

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

pub fn bits() -> impl Iterator<Item = (ControllerButton, u16)> {
    EnumMap::from_fn(bit).into_iter()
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
mod tests {
    #[test]
    fn exactly_one_button_decodes_each_bound_bit() {
        for (button, mask) in super::bits() {
            assert_eq!(super::single_button(mask), Some(button));
        }
        for other in [0, 1, 0x30, u16::MAX] {
            assert_eq!(super::single_button(other), None);
        }
    }
}
