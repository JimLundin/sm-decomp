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

    #[must_use]
    pub const fn two_finished(self) -> Option<[Set<ControllerButton>; 2]> {
        match self {
            Self::TwoFinished(pressed) => Some(pressed),
            Self::NoneFinished | Self::OneFinished(_) => None,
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
        .members()
        .into_iter()
        .filter_map(action_of)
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
        CursorStep::Up => next_after(
            from,
            &top_to_bottom.iter().copied().rev().collect::<Vec<T>>(),
        ),
        CursorStep::Down => next_after(from, top_to_bottom),
    }
}

fn next_after<T: Copy + PartialEq>(from: T, order: &[T]) -> T {
    order
        .iter()
        .copied()
        .cycle()
        .skip_while(|&item| item != from)
        .nth(1)
        .unwrap_or(from)
}
