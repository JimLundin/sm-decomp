use crate::events::HudEvent;
use crate::her_control::{MovedBy, she_can_switch};
use crate::inputs::{CancelButton, Controls, Dropped, SelectButton, StockAtStart};
use crate::item::SelectableItem;
use crate::state::Selection;

impl Selection {
    pub(crate) const fn apply_drop(&mut self, dropped: Dropped) {
        *self = match (dropped, *self) {
            (Dropped::Selection, _) => Self::None,
            (Dropped::OneShotItemAlone, Self::OneShot(item)) => Self::Item(item),
            (Dropped::Nothing | Dropped::OneShotItemAlone, unchanged) => unchanged,
        };
    }

    fn cycle(&mut self, stock: StockAtStart, cancel: CancelButton) {
        let current = self.item();
        let next = SelectableItem::ORDER
            .into_iter()
            .find(|&item| Some(item) > current && stock.has(item));
        *self = match (next, cancel) {
            (None, _) => Self::None,
            (Some(item), CancelButton::Held) => Self::OneShot(item),
            (Some(item), CancelButton::NotPressed | CancelButton::Pressed) => Self::Item(item),
        };
    }

    pub(crate) fn respond_to_controls(
        &mut self,
        controls: Controls,
        moved_by: MovedBy,
        stock: StockAtStart,
    ) -> Option<HudEvent> {
        if !she_can_switch(moved_by, controls.facing) {
            return None;
        }
        match (controls.cancel, controls.select) {
            (CancelButton::Pressed, _) => self.apply_drop(Dropped::Selection),
            (cancel, SelectButton::Pressed) => self.cycle(stock, cancel),
            (_, SelectButton::NotPressed) => return None,
        }
        Some(HudEvent::Switched { item: self.item() })
    }
}
