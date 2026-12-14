use crate::state::{DemoCount, MenuInspection};

use crate::files::{Refusal, SaveFiles};
use crate::format::SaveFormat;
use crate::read::ReadReceipt;
use crate::selection::MENU_ORDER;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BootReport {
    pub inspected: Vec<ReadReceipt>,
    pub demos: DemoCount,
}

impl<F: SaveFormat> SaveFiles<F> {
    pub fn boot_files(&mut self) -> Result<BootReport, Refusal> {
        self.admit()?;
        self.state.menu = MenuInspection::Uninspected;
        let mut inspected = Vec::new();
        let found = MENU_ORDER.iter().any(|&slot| {
            let receipt = self.read(slot);
            let valid = receipt.is_valid();
            inspected.push(receipt);
            valid
        });
        let demos = if found {
            self.demos_by_mark()
        } else {
            self.state.cartridge.mark = self.format.incomplete_mark();
            DemoCount::Three
        };
        Ok(BootReport { inspected, demos })
    }

    /// The demo sets a boot that found a valid save offers: four once the game is completed.
    fn demos_by_mark(&self) -> DemoCount {
        if self.state.cartridge.mark == self.format.completed_mark() {
            DemoCount::Four
        } else {
            DemoCount::Three
        }
    }
}
