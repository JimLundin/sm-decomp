use core::ops::ControlFlow;

use types::file_select::Slot;

use crate::state::{DemoCount, MenuInspection};

use crate::files::{Refusal, SaveFiles};
use crate::format::StorageRules;
use crate::read::ReadReceipt;
use crate::selection::MENU_ORDER;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BootReport {
    pub inspected: Vec<ReadReceipt>,
    pub demos: DemoCount,
}

impl<F: StorageRules> SaveFiles<F> {
    pub fn boot_files(&mut self) -> Result<BootReport, Refusal> {
        self.admit()?;
        self.state.note_menu(MenuInspection::Uninspected);
        match MENU_ORDER
            .iter()
            .try_fold(Vec::new(), |seen, &slot| self.inspect(seen, slot))
        {
            ControlFlow::Break(inspected) => Ok(BootReport {
                inspected,
                demos: self.demos_by_mark(),
            }),
            ControlFlow::Continue(inspected) => {
                self.state
                    .cartridge
                    .record_mark(crate::state::Completion::Incomplete);
                Ok(BootReport {
                    inspected,
                    demos: DemoCount::Three,
                })
            }
        }
    }

    fn inspect(
        &mut self,
        seen: Vec<ReadReceipt>,
        slot: Slot,
    ) -> ControlFlow<Vec<ReadReceipt>, Vec<ReadReceipt>> {
        let receipt = self.read(slot);
        if receipt.is_valid() {
            ControlFlow::Break(appended(seen, receipt))
        } else {
            ControlFlow::Continue(appended(seen, receipt))
        }
    }

    fn demos_by_mark(&self) -> DemoCount {
        if self.state.cartridge.mark == crate::state::Completion::Completed {
            DemoCount::Four
        } else {
            DemoCount::Three
        }
    }
}

fn appended(seen: Vec<ReadReceipt>, receipt: ReadReceipt) -> Vec<ReadReceipt> {
    seen.into_iter().chain([receipt]).collect()
}
