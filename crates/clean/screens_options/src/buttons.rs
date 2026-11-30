use enum_map::Enum;
use types::{ControllerButton, Set};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum)]
pub enum MenuAction {
    Up,
    Down,
    Back,
    Choose,
    Sideways,
}

pub type Actions = Set<MenuAction>;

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

pub fn actions(pressed: Set<ControllerButton>) -> Actions {
    pressed
        .into_iter()
        .filter(|&(_, down)| down)
        .filter_map(|(button, _)| action(button))
        .map(|action| (action, true))
        .collect()
}
