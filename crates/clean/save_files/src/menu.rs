use crate::state::MenuInspection;
use types::file_select::Slot;

use crate::files::{Refusal, SaveFiles};
use crate::format::StorageRules;
use crate::read::ReadReceipt;
use crate::selection::MENU_ORDER;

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

impl<F: StorageRules> SaveFiles<F> {
    pub fn menu_files(&mut self) -> Result<MenuReport, Refusal> {
        self.admit()?;
        let receipts = MENU_ORDER.iter().map(|&slot| self.read(slot)).collect();
        let report = MenuReport {
            receipts,
            cursor: self.state.cartridge.selection.unwrap_or(Slot::First),
        };
        self.state.note_menu(MenuInspection::Inspected {
            valid: report.valid_files(),
            cursor: report.cursor,
        });
        Ok(report)
    }
}
