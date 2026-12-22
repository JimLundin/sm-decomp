use crate::state::RememberedSelection;
use types::file_select::Slot;

pub(crate) const MENU_ORDER: &[Slot] = &[Slot::First, Slot::Second, Slot::Third];

#[must_use]
pub const fn slot_number(slot: Slot) -> u16 {
    match slot {
        Slot::First => 0,
        Slot::Second => 1,
        Slot::Third => 2,
    }
}

fn numbered_slot(number: u16) -> Option<Slot> {
    MENU_ORDER
        .iter()
        .copied()
        .find(|&slot| slot_number(slot) == number)
}

#[must_use]
pub const fn selection_of(slot: Slot) -> RememberedSelection {
    let number = slot_number(slot);
    RememberedSelection {
        slot_word: number,
        check_word: !number,
    }
}

#[must_use]
pub fn initial_cursor(selection: RememberedSelection) -> Slot {
    let check_passes = selection.slot_word & selection.check_word == 0;
    match numbered_slot(selection.slot_word) {
        Some(slot) if check_passes => slot,
        Some(_) | None => Slot::First,
    }
}
