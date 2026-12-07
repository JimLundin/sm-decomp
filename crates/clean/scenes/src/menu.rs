use core::slice;

use enum_map::Enum;
use types::{ControllerButton, FrameEnd, Set};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum)]
pub(crate) enum MenuAction {
    Choose,
    Up,
    Down,
    Back,
    Sideways,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuSound {
    MenuOpens,
    CursorMoved,
    ChoiceMade,
    Selected,
}

const fn action_of(button: ControllerButton) -> Option<MenuAction> {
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

pub(crate) fn actions(pressed: Set<ControllerButton>) -> Set<MenuAction> {
    pressed
        .into_iter()
        .filter(|&(_, down)| down)
        .filter_map(|(button, _)| action_of(button))
        .map(|action| (action, true))
        .collect()
}

pub(crate) const fn finished_frames(end: &FrameEnd) -> &[Set<ControllerButton>] {
    match end {
        FrameEnd::NoneFinished => &[],
        FrameEnd::OneFinished(pressed) => slice::from_ref(pressed),
        FrameEnd::TwoFinished(both) => both,
    }
}
