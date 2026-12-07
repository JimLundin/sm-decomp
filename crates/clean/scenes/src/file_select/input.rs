use core::slice;

use enum_map::Enum;
use types::file_select::Slot;
use types::{ControllerButton, FrameEnd, Set};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum)]
pub enum MenuAction {
    Choose,
    Up,
    Down,
    Back,
}

const fn action_of(button: ControllerButton) -> Option<MenuAction> {
    match button {
        ControllerButton::A | ControllerButton::Start => Some(MenuAction::Choose),
        ControllerButton::B => Some(MenuAction::Back),
        ControllerButton::Up => Some(MenuAction::Up),
        ControllerButton::Down => Some(MenuAction::Down),
        ControllerButton::X
        | ControllerButton::Y
        | ControllerButton::L
        | ControllerButton::R
        | ControllerButton::Select
        | ControllerButton::Left
        | ControllerButton::Right => None,
    }
}

#[must_use]
pub fn actions(pressed: Set<ControllerButton>) -> Set<MenuAction> {
    pressed
        .iter()
        .filter(|&(_, &is_in)| is_in)
        .filter_map(|(button, _)| action_of(button))
        .map(|action| (action, true))
        .collect()
}

pub const fn finished_frames(end: &FrameEnd) -> &[Set<ControllerButton>] {
    match end {
        FrameEnd::NoneFinished => &[],
        FrameEnd::OneFinished(pressed) => slice::from_ref(pressed),
        FrameEnd::TwoFinished(both) => both,
    }
}

pub trait SaveMemory {
    fn files(&self) -> Set<Slot>;
    fn last_chosen(&self) -> Option<Slot>;
}
