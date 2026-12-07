use types::Members;
use types::file_select::{CopyAndClear, MenuItem, Slot};

use crate::file_select::input::SaveMemory;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CursorStep {
    Up,
    Down,
}

struct Skip {
    onto: MenuItem,
    to: MenuItem,
}

const fn skips(step: CursorStep) -> &'static [Skip] {
    match step {
        CursorStep::Up => &[Skip {
            onto: MenuItem::Clear,
            to: MenuItem::File(Slot::Third),
        }],
        CursorStep::Down => &[
            Skip {
                onto: MenuItem::Copy,
                to: MenuItem::Exit,
            },
            Skip {
                onto: MenuItem::Clear,
                to: MenuItem::Exit,
            },
        ],
    }
}

#[must_use]
pub fn stepped(from: MenuItem, step: CursorStep, offer: CopyAndClear) -> MenuItem {
    let next = neighbour(from, step);
    match offer {
        CopyAndClear::Offered => next,
        CopyAndClear::NotOffered => skips(step)
            .iter()
            .find(|skip| skip.onto == next)
            .map_or(next, |skip| skip.to),
    }
}

fn neighbour(from: MenuItem, step: CursorStep) -> MenuItem {
    match step {
        CursorStep::Up => next_after(from, MenuItem::TOP_TO_BOTTOM.iter().rev()),
        CursorStep::Down => next_after(from, MenuItem::TOP_TO_BOTTOM.iter()),
    }
}

fn next_after<'a>(from: MenuItem, order: impl Iterator<Item = &'a MenuItem> + Clone) -> MenuItem {
    order
        .cycle()
        .skip_while(|&&item| item != from)
        .nth(1)
        .copied()
        .unwrap_or(from)
}

#[must_use]
pub fn starting_item(save: &impl SaveMemory) -> MenuItem {
    MenuItem::File(save.last_chosen().unwrap_or(Slot::First))
}

#[must_use]
pub fn offer(save: &impl SaveMemory) -> CopyAndClear {
    if save.files().count().0 == 0 {
        CopyAndClear::NotOffered
    } else {
        CopyAndClear::Offered
    }
}
