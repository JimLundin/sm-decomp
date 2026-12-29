use core::num::Wrapping;

use crate::progress::inventory::Inventory;
use crate::progress::rules::Rules;

impl Inventory {
    #[must_use]
    pub fn item_percentage(&self, rules: &Rules) -> u32 {
        let tanks = rules
            .divisors
            .iter()
            .map(|(supply, &divisor)| supply.capacity(&self.supplies) / divisor);
        tanks
            .chain([self.items.count(), self.beams.count()].map(|Wrapping(count)| count))
            .map(u32::from)
            .sum()
    }
}
