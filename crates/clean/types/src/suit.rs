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

pub mod rows {
    use super::{EnumMap, Suit};
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    #[derive(Serialize, Deserialize)]
    struct Rows<T> {
        power: T,
        varia: T,
        gravity: T,
    }

    pub fn serialize<S: Serializer, T: Serialize>(
        rows: &EnumMap<Suit, T>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        let [power, varia, gravity] = rows.as_array();
        Rows {
            power,
            varia,
            gravity,
        }
        .serialize(serializer)
    }

    pub fn deserialize<'de, D: Deserializer<'de>, T: Copy + Deserialize<'de>>(
        deserializer: D,
    ) -> Result<EnumMap<Suit, T>, D::Error> {
        let Rows {
            power,
            varia,
            gravity,
        } = Rows::deserialize(deserializer)?;
        Ok(EnumMap::from_array([power, varia, gravity]))
    }
}
