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
        for &slot in MENU_ORDER {
            let receipt = self.read(slot);
            let found = receipt.is_valid();
            inspected.push(receipt);
            if found {
                let demos = self.demos_by_mark();
                return Ok(BootReport { inspected, demos });
            }
        }
        self.state.cartridge.mark = self.format.incomplete_mark();
        Ok(BootReport {
            inspected,
            demos: DemoCount::Three,
        })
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
