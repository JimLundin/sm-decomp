use types::item_controls::{ItemControlAnswer, ItemControlOutcome, ItemControls};

use crate::events::HudEvent;
use crate::her_control::{MovedBy, she_can_switch};
use crate::inputs::{CancelButton, Controls, Dropped, SelectButton, StockAtStart};
use crate::item::CYCLE_ORDER;
use crate::state::Selection;

impl Selection {
    /// Applies a drop from another domain, independently of the item-controls opportunity.
    pub const fn apply_drop(&mut self, dropped: Dropped) {
        *self = match (dropped, *self) {
            (Dropped::Selection, _) => Self::None,
            (Dropped::OneShotItemAlone, Self::OneShot(item)) => Self::Item(item),
            (Dropped::Nothing | Dropped::OneShotItemAlone, unchanged) => unchanged,
        };
    }

    fn cycle(&mut self, stock: StockAtStart, cancel: CancelButton) {
        let current = self.item();
        let mut order = CYCLE_ORDER.into_iter();
        if let Some(current) = current {
            let _ = order.find(|&item| item == current);
        }
        let next = order.find(|&item| stock.has(item));
        *self = match (next, cancel) {
            (None, _) => Self::None,
            (Some(item), CancelButton::Held) => Self::OneShot(item),
            (Some(item), CancelButton::NotPressed | CancelButton::Pressed) => Self::Item(item),
        };
    }

    /// Runs the turn's item-controls opportunity without dropping the selection or drawing the HUD.
    pub fn run_item_controls(
        &mut self,
        decision: ItemControls,
        controls: Controls,
        moved_by: MovedBy,
        stock: StockAtStart,
    ) -> (ItemControlOutcome, Option<HudEvent>) {
        if decision == ItemControls::Skipped {
            return (ItemControlOutcome::Skipped, None);
        }
        let before = self.item();
        let eligible = she_can_switch(moved_by, controls.facing);
        let switched = if eligible {
            self.respond_to_controls(controls, stock)
        } else {
            None
        };
        let answer = ItemControlAnswer {
            eligible,
            before,
            after: self.item(),
        };
        (ItemControlOutcome::Ran(answer), switched)
    }

    fn respond_to_controls(&mut self, controls: Controls, stock: StockAtStart) -> Option<HudEvent> {
        match (controls.cancel, controls.select) {
            (CancelButton::Pressed, _) => self.apply_drop(Dropped::Selection),
            (cancel, SelectButton::Pressed) => self.cycle(stock, cancel),
            (_, SelectButton::NotPressed) => return None,
        }
        Some(HudEvent::Switched { item: self.item() })
    }
}
