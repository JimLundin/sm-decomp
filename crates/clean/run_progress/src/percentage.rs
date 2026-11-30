use core::num::Wrapping;

use types::Members;

use crate::inventory::{Count, Inventory};
use crate::rules::Rules;

impl Inventory {
    #[must_use]
    pub fn item_percentage(&self, rules: &Rules) -> Count {
        let share = |(supply, capacity): (_, &Count)| capacity.0 / rules.divisors[supply];
        let tanks: Count = self.capacity.0.iter().map(share).map(Wrapping).sum();
        tanks + self.items.count() + self.beams.count()
    }
}
