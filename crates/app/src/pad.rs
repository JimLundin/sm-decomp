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
