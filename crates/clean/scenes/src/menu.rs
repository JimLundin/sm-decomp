use core::slice;

use enum_map::Enum;
use types::{ControllerButton, Set};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameEnd {
    NoneFinished,
    OneFinished(Set<ControllerButton>),
    TwoFinished([Set<ControllerButton>; 2]),
}

impl FrameEnd {
    #[must_use]
    pub const fn cut(self) -> crate::cut::CutEnd {
        match self {
            Self::NoneFinished => crate::cut::CutEnd::Unfinished,
            Self::OneFinished(_) | Self::TwoFinished(_) => crate::cut::CutEnd::Finished,
        }
    }
}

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CursorStep {
    Up,
    Down,
}

pub(crate) fn neighbour<T: Copy + PartialEq>(top_to_bottom: &[T], from: T, step: CursorStep) -> T {
    match step {
        CursorStep::Up => next_after(from, top_to_bottom.iter().rev()),
        CursorStep::Down => next_after(from, top_to_bottom.iter()),
    }
}

fn next_after<'a, T: Copy + PartialEq + 'a>(
    from: T,
    order: impl Iterator<Item = &'a T> + Clone,
) -> T {
    order
        .cycle()
        .skip_while(|&&item| item != from)
        .nth(1)
        .copied()
        .unwrap_or(from)
}
