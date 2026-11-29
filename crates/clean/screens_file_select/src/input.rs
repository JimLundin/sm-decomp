//! What file select reads: the frames finished by a frame end, the buttons just pressed as each
//! began, and save memory.

use core::slice;

use enum_map::Enum;
use types::file_select::Slot;
use types::{ControllerButton, FrameEnd, Set};

/// What the player asks of the menu, from the buttons just pressed as a finished frame began.
///
/// Listed in the order the menu looks at them (`ItemPressed`, `CursorMoves`): the first pressed
/// acts alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum)]
pub enum MenuAction {
    /// Act on the item under the cursor.
    Choose,
    /// The cursor to the item above.
    Up,
    /// The cursor to the item below.
    Down,
    /// Back to the title.
    Back,
}

/// Spec: `MenuButtons`. What each button asks of the menu: A and Start choose, B goes back, Up
/// and Down move the cursor; X, Y, L, R, Select, Left and Right ask nothing.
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

/// Spec: `MenuButtons`. What the buttons just pressed ask of the menu.
#[must_use]
pub fn actions(pressed: Set<ControllerButton>) -> Set<MenuAction> {
    pressed
        .iter()
        .filter(|&(_, &is_in)| is_in)
        .filter_map(|(button, _)| action_of(button))
        .map(|action| (action, true))
        .collect()
}

/// The frames a frame end finished, oldest first, each as the buttons just pressed as it began:
/// none, one or two.
pub const fn finished_frames(end: &FrameEnd) -> &[Set<ControllerButton>] {
    match end {
        FrameEnd::NoneFinished => &[],
        FrameEnd::OneFinished(pressed) => slice::from_ref(pressed),
        FrameEnd::TwoFinished(both) => both,
    }
}

/// Save memory's owner, which file select asks, on the load's fourth finished frame, about the
/// slots.
pub trait SaveMemory {
    /// The slots that hold a file.
    fn files(&self) -> Set<Slot>;
    /// The slot chosen last, if save memory holds a valid one.
    fn last_chosen(&self) -> Option<Slot>;
}
