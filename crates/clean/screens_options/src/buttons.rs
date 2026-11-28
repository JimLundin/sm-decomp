//! Spec: `OptionsButtons`. What the player asks of the menu with each button of the pad.

use enum_map::Enum;
use types::Set;

use crate::frame::{Button, Pressed};

/// What the player asks of the menu with a button just pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum)]
pub enum MenuAction {
    /// The item above.
    Up,
    /// The item below.
    Down,
    /// Back.
    Back,
    /// Act on the item under the cursor.
    Choose,
    /// Switch the special setting under the cursor.
    Sideways,
}

/// The actions asked for in one finished frame.
pub type Actions = Set<MenuAction>;

/// Spec: `OptionsButtons`. A and Start choose, B goes back, Up and Down move, Left and Right go
/// sideways; X, Y, L, R and Select do nothing in the menu.
const fn action(button: Button) -> Option<MenuAction> {
    match button {
        Button::A | Button::Start => Some(MenuAction::Choose),
        Button::B => Some(MenuAction::Back),
        Button::Up => Some(MenuAction::Up),
        Button::Down => Some(MenuAction::Down),
        Button::Left | Button::Right => Some(MenuAction::Sideways),
        Button::X | Button::Y | Button::L | Button::R | Button::Select => None,
    }
}

/// Spec: `OptionsButtons`. The actions the buttons just pressed ask for.
pub fn actions(pressed: Pressed) -> Actions {
    pressed
        .into_iter()
        .filter(|&(_, down)| down)
        .filter_map(|(button, _)| action(button))
        .map(|action| (action, true))
        .collect()
}
