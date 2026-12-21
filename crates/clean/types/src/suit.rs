use enum_map::Enum;
use serde::{Deserialize, Serialize};

use crate::{Item, Set};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, Serialize, Deserialize)]
pub enum Suit {
    Power,
    Varia,
    Gravity,
}

impl Suit {
    #[must_use]
    pub fn of(items: &Set<Item>) -> Self {
        if items.contains(Item::GravitySuit) {
            Self::Gravity
        } else if items.contains(Item::VariaSuit) {
            Self::Varia
        } else {
            Self::Power
        }
    }
}
