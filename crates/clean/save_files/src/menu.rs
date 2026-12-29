use crate::state::MenuInspection;
use types::file_select::Slot;

use crate::files::{Refusal, SaveFiles};
use crate::format::SaveFormat;
use crate::read::ReadReceipt;
use crate::selection::{MENU_ORDER, initial_cursor};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuReport {
    pub receipts: Vec<ReadReceipt>,
    pub cursor: Slot,
}

impl MenuReport {
    #[must_use]
    pub fn valid_files(&self) -> types::Set<Slot> {
        self.receipts
            .iter()
            .filter(|receipt| receipt.is_valid())
            .map(|receipt| receipt.slot)
            .collect()
    }
}

impl<F: SaveFormat> SaveFiles<F> {
    pub fn menu_files(&mut self) -> Result<MenuReport, Refusal> {
        self.admit()?;
        let receipts = MENU_ORDER.iter().map(|&slot| self.read(slot)).collect();
        self.state.note_menu(MenuInspection::Inspected);
        Ok(MenuReport {
            receipts,
            cursor: initial_cursor(self.state.cartridge.selection),
        })
    }
}
