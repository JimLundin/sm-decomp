use serde::{Deserialize, Serialize};
use types::suit::Suit;
use types::{Item, Set};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Spin {
    Plain,
    SpaceJump,
    ScrewAttack,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "Set<Item>", into = "Set<Item>")]
pub struct Equipment {
    switched_on: Set<Item>,
    suit: Suit,
    spin: Spin,
}

impl Equipment {
    #[must_use]
    pub const fn switched_on(&self) -> &Set<Item> {
        &self.switched_on
    }

    #[must_use]
    pub const fn suit(self) -> Suit {
        self.suit
    }

    #[must_use]
    pub const fn spin(self) -> Spin {
        self.spin
    }
}

impl From<Set<Item>> for Equipment {
    fn from(switched_on: Set<Item>) -> Self {
        let spin = if switched_on.contains(Item::ScrewAttack) {
            Spin::ScrewAttack
        } else if switched_on.contains(Item::SpaceJump) {
            Spin::SpaceJump
        } else {
            Spin::Plain
        };
        Self {
            suit: Suit::of(&switched_on),
            spin,
            switched_on,
        }
    }
}

impl From<Equipment> for Set<Item> {
    fn from(equipment: Equipment) -> Self {
        equipment.switched_on
    }
}
