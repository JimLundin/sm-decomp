use enum_map::{Enum, EnumMap};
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rows<T> {
    pub power: T,
    pub varia: T,
    pub gravity: T,
}

impl<T> Rows<T> {
    #[must_use]
    pub const fn of(rows: &EnumMap<Suit, T>) -> Rows<&T> {
        let [power, varia, gravity] = rows.as_array();
        Rows {
            power,
            varia,
            gravity,
        }
    }

    #[must_use]
    pub fn into_map(self) -> EnumMap<Suit, T> {
        let Self {
            power,
            varia,
            gravity,
        } = self;
        EnumMap::from_array([power, varia, gravity])
    }
}
