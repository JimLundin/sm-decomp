//! Spec: `OptionsButtons`. What the player asks of the menu with each button of the pad.

use enum_map::Enum;
use types::{ControllerButton, Set};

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
const fn action(button: ControllerButton) -> Option<MenuAction> {
    match button {
        ControllerButton::A | ControllerButton::Start => Some(MenuAction::Choose),
        ControllerButton::B => Some(MenuAction::Back),
        ControllerButton::Up => Some(MenuAction::Up),
        ControllerButton::Down => Some(MenuAction::Down),
        ControllerButton::Left | ControllerButton::Right => Some(MenuAction::Sideways),
        ControllerButton::X
        | ControllerButton::Y
        | ControllerButton::L
        | ControllerButton::R
        | ControllerButton::Select => None,
    }
}

/// Spec: `OptionsButtons`. The actions the buttons just pressed ask for.
pub fn actions(pressed: Set<ControllerButton>) -> Actions {
    pressed
        .into_iter()
        .filter(|&(_, down)| down)
        .filter_map(|(button, _)| action(button))
        .map(|action| (action, true))
        .collect()
}
