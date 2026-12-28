use types::item_controls::{
    ItemControlAnswer, ItemControlOutcome, ItemControls, ItemSwitchEligibility,
};

use crate::events::HudEvent;
use crate::her_control::{MovedBy, she_can_switch};
use crate::inputs::{CancelButton, Controls, Dropped, SelectButton, StockAtStart};
use crate::item::next_item;
use crate::state::Selection;

impl Selection {
    pub const fn apply_drop(&mut self, dropped: Dropped) {
        *self = match (dropped, *self) {
            (Dropped::Selection, _) => Self::None,
            (Dropped::OneShotItemAlone, Self::OneShot(item)) => Self::Item(item),
            (Dropped::Nothing | Dropped::OneShotItemAlone, unchanged) => unchanged,
        };
    }

    fn cycle(&mut self, stock: StockAtStart, cancel: CancelButton) {
        let next = core::iter::successors(next_item(self.item()), |&item| next_item(Some(item)))
            .find(|&item| stock.has(item));
        *self = match (next, cancel) {
            (None, _) => Self::None,
            (Some(item), CancelButton::Held) => Self::OneShot(item),
            (Some(item), CancelButton::NotPressed | CancelButton::Pressed) => Self::Item(item),
        };
    }

    pub fn run_item_controls(
        &mut self,
        decision: ItemControls,
        (controls, moved_by): (Controls, MovedBy),
        stock: StockAtStart,
    ) -> (ItemControlOutcome, Option<HudEvent>) {
        if decision == ItemControls::Skipped {
            (ItemControlOutcome::Skipped, None)
        } else {
            let before = self.item();
            let eligibility = she_can_switch(moved_by, controls.facing);
            let switched = match eligibility {
                ItemSwitchEligibility::CanSwitch => self.respond_to_controls(controls, stock),
                ItemSwitchEligibility::CannotSwitch => None,
            };
            let answer = ItemControlAnswer {
                eligibility,
                before,
                after: self.item(),
            };
            (ItemControlOutcome::Ran(answer), switched)
        }
    }

    fn respond_to_controls(&mut self, controls: Controls, stock: StockAtStart) -> Option<HudEvent> {
        match (controls.cancel, controls.select) {
            (CancelButton::Pressed, _) => {
                self.apply_drop(Dropped::Selection);
                Some(HudEvent::Switched { item: self.item() })
            }
            (cancel, SelectButton::Pressed) => {
                self.cycle(stock, cancel);
                Some(HudEvent::Switched { item: self.item() })
            }
            (_, SelectButton::NotPressed) => None,
        }
    }
}
