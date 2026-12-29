use types::item_controls::{
    ItemControlAnswer, ItemControlOutcome, ItemControls, ItemSwitchEligibility,
};

use crate::events::HudEvent;
use crate::her_control::{MovedBy, she_can_switch};
use crate::inputs::{CancelButton, Controls, Dropped, SelectButton, StockAtStart};
use crate::item::next_item;
use crate::state::Selection;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ItemControlInputs {
    pub controls: Controls,
    pub moved_by: MovedBy,
    pub stock: StockAtStart,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ItemControlTurn {
    pub outcome: ItemControlOutcome,
    pub switched: Option<HudEvent>,
}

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
        ItemControlInputs {
            controls,
            moved_by,
            stock,
        }: ItemControlInputs,
    ) -> ItemControlTurn {
        if decision == ItemControls::Skipped {
            ItemControlTurn {
                outcome: ItemControlOutcome::Skipped,
                switched: None,
            }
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
            ItemControlTurn {
                outcome: ItemControlOutcome::Ran(answer),
                switched,
            }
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
