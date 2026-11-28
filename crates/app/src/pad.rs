//! The keyboard as the pad: which key holds which button.

use game::production::played::live::{Joypad, button};

/// Keysyms the pad reads, and the button each holds.
pub const KEYS: [(u32, Joypad); 12] = [
    (UP, button::UP),
    (DOWN, button::DOWN),
    (LEFT, button::LEFT),
    (RIGHT, button::RIGHT),
    (Z, button::B),
    (X, button::A),
    (0x0061, button::Y),
    (0x0073, button::X),
    (0x0071, button::L),
    (0x0077, button::R),
    (0xff0d, button::START),
    (0xffe2, button::SELECT),
];

/// The arrow keys' keysyms.
pub const UP: u32 = 0xff52;
/// Down.
pub const DOWN: u32 = 0xff54;
/// Left.
pub const LEFT: u32 = 0xff51;
/// Right.
pub const RIGHT: u32 = 0xff53;
/// The Z key, which holds B.
pub const Z: u32 = 0x007a;
/// The X key, which holds A.
pub const X: u32 = 0x0078;
/// Escape, which closes the window.
pub const ESCAPE: u32 = 0xff1b;

/// The button `keysym` holds, if any.
#[must_use]
pub fn button(keysym: u32) -> Option<Joypad> {
    KEYS.iter()
        .find(|(each, _)| *each == keysym)
        .map(|&(_, button)| button)
}

#[cfg(test)]
mod tests {
    use game::production::played::live::button as pad;

    use super::{DOWN, ESCAPE, KEYS, LEFT, RIGHT, UP, X, Z, button};

    #[test]
    fn each_key_holds_its_button() {
        let bound = [
            (UP, pad::UP),
            (DOWN, pad::DOWN),
            (LEFT, pad::LEFT),
            (RIGHT, pad::RIGHT),
            (Z, pad::B),
            (X, pad::A),
            (0x61, pad::Y),
            (0x73, pad::X),
            (0x71, pad::L),
            (0x77, pad::R),
            (0xff0d, pad::START),
            (0xffe2, pad::SELECT),
        ];
        for (keysym, held) in bound {
            assert_eq!(button(keysym), Some(held), "{keysym:#x}");
        }
    }

    #[test]
    fn escape_and_unbound_keys_hold_nothing() {
        assert_eq!(button(ESCAPE), None);
        assert_eq!(button(0x20), None);
    }

    #[test]
    fn each_button_has_one_key() {
        let mut bits: Vec<u16> = KEYS.iter().map(|(_, held)| held.0).collect();
        assert!(bits.iter().all(|bit| bit.is_power_of_two()));
        bits.sort_unstable();
        bits.dedup();
        assert_eq!(bits.len(), KEYS.len());
    }
}
