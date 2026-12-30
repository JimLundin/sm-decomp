use enum_map::{Enum, EnumMap};
use serde::{Deserialize, Serialize};

use crate::WholeEnergy;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Enum, Serialize, Deserialize)]
pub enum Ammo {
    Missiles,
    SuperMissiles,
    PowerBombs,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stock {
    pub count: u16,
    pub capacity: u16,
}

impl Stock {
    pub const EMPTY: Self = Self {
        count: 0,
        capacity: 0,
    };

    #[must_use]
    pub const fn spent_one(self) -> Option<Self> {
        match self.count.checked_sub(1) {
            Some(count) => Some(Self { count, ..self }),
            None => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReserveMode {
    Automatic,
    Manual,
    NoTank,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reserve {
    pub energy: WholeEnergy,
    pub capacity: WholeEnergy,
    pub mode: ReserveMode,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Supplies {
    pub energy_capacity: WholeEnergy,
    pub reserve: Reserve,
    pub ammunition: EnumMap<Ammo, Stock>,
}

impl Supplies {
    #[must_use]
    pub fn with_stock(self, ammo: Ammo, stock: Stock) -> Self {
        Self {
            ammunition: self
                .ammunition
                .map(|kind, held| if kind == ammo { stock } else { held }),
            ..self
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, Serialize, Deserialize)]
pub enum Selectable {
    Ammo(Ammo),
    GrappleBeam,
    XRayScope,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MissileSelection {
    Unselected,
    Selected,
    OneShot,
}
