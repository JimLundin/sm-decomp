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
    pub selection: Selection,
    pub outcome: ItemControlOutcome,
    pub switched: Option<HudEvent>,
}

impl Selection {
    #[must_use]
    pub const fn dropped(self, dropped: Dropped) -> Self {
        match (dropped, self) {
            (Dropped::Selection, _) => Self::None,
            (Dropped::OneShotItemAlone, Self::OneShot(item)) => Self::Item(item),
            (Dropped::Nothing | Dropped::OneShotItemAlone, unchanged) => unchanged,
        }
    }

    fn cycled(self, stock: StockAtStart, cancel: CancelButton) -> Self {
        let next = core::iter::successors(next_item(self.item()), |&item| next_item(Some(item)))
            .find(|&item| stock.has(item));
        match (next, cancel) {
            (None, _) => Self::None,
            (Some(item), CancelButton::Held) => Self::OneShot(item),
            (Some(item), CancelButton::NotPressed | CancelButton::Pressed) => Self::Item(item),
        }
    }

    #[must_use]
    pub fn run_item_controls(
        self,
        decision: ItemControls,
        ItemControlInputs {
            controls,
            moved_by,
            stock,
        }: ItemControlInputs,
    ) -> ItemControlTurn {
        if decision == ItemControls::Skipped {
            ItemControlTurn {
                selection: self,
                outcome: ItemControlOutcome::Skipped,
                switched: None,
            }
        } else {
            let eligibility = she_can_switch(moved_by, controls.facing);
            let responded = match eligibility {
                ItemSwitchEligibility::CanSwitch => self.responded(controls, stock),
                ItemSwitchEligibility::CannotSwitch => None,
            };
            let selection = responded.unwrap_or(self);
            let answer = ItemControlAnswer {
                eligibility,
                before: self.item(),
                after: selection.item(),
            };
            ItemControlTurn {
                selection,
                outcome: ItemControlOutcome::Ran(answer),
                switched: responded.map(|next| HudEvent::Switched { item: next.item() }),
            }
        }
    }

    fn responded(self, controls: Controls, stock: StockAtStart) -> Option<Self> {
        match (controls.cancel, controls.select) {
            (CancelButton::Pressed, _) => Some(self.dropped(Dropped::Selection)),
            (cancel, SelectButton::Pressed) => Some(self.cycled(stock, cancel)),
            (_, SelectButton::NotPressed) => None,
        }
    }
}
