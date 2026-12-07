use types::Members;

use crate::progress::inventory::Inventory;
use crate::progress::rules::Rules;
use crate::progress::supply::Capacity;

impl Inventory {
    #[must_use]
    pub fn item_percentage(&self, rules: &Rules) -> u32 {
        let tanks = rules
            .divisors
            .iter()
            .map(|(supply, &divisor)| self.supplies.capacity(supply) / divisor);
        tanks
            .chain([self.items.count().0, self.beams.count().0])
            .map(u32::from)
            .sum()
    }
}
