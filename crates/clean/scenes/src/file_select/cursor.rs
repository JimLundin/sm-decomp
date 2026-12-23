use crate::file_select::phase::{CopyAndClear, MenuItem};
use types::file_select::Slot;

use crate::file_select::input::SaveMemory;
use crate::menu::{self, CursorStep};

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
pub(crate) fn stepped(from: MenuItem, step: CursorStep, offer: CopyAndClear) -> MenuItem {
    let next = menu::neighbour(&MenuItem::TOP_TO_BOTTOM, from, step);
    match offer {
        CopyAndClear::Offered => next,
        CopyAndClear::NotOffered => past_skips(next, step),
    }
}

fn past_skips(next: MenuItem, step: CursorStep) -> MenuItem {
    skips(step)
        .iter()
        .find(|skip| skip.onto == next)
        .map(|skip| skip.to)
        .unwrap_or(next)
}

#[must_use]
pub(crate) fn starting_item(save: &impl SaveMemory) -> MenuItem {
    MenuItem::File(save.last_chosen().unwrap_or(Slot::First))
}

#[must_use]
pub(crate) fn offer(save: &impl SaveMemory) -> CopyAndClear {
    if save.files().is_empty() {
        CopyAndClear::NotOffered
    } else {
        CopyAndClear::Offered
    }
}
