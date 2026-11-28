//! What file select reads: how each frame ended, the pad's buttons just pressed, and save memory.

use enum_map::Enum;
use types::Set;
use types::file_select::Slot;

/// A button of the controller's pad.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum)]
pub enum ControllerButton {
    /// The A button.
    A,
    /// The B button.
    B,
    /// The X button.
    X,
    /// The Y button.
    Y,
    /// The left shoulder button.
    L,
    /// The right shoulder button.
    R,
    /// The Start button.
    Start,
    /// The Select button.
    Select,
    /// Up on the pad.
    Up,
    /// Down on the pad.
    Down,
    /// Left on the pad.
    Left,
    /// Right on the pad.
    Right,
}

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

/// How a frame ended, as the platform tells it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameEnd {
    /// The game was still busy: no frame finished, and nothing changes.
    Busy,
    /// A frame finished, with the pad's buttons just pressed as it began.
    Finished(Set<ControllerButton>),
}

/// Save memory's owner, which file select asks, on the load's fourth finished frame end, about
/// the slots.
pub trait SaveMemory {
    /// The slots that hold a file.
    fn files(&self) -> Set<Slot>;
    /// The slot chosen last, if save memory holds a valid one.
    fn last_chosen(&self) -> Option<Slot>;
}
