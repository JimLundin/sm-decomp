use core::num::Wrapping;

use enum_map::{Enum, EnumMap, enum_map};
use types::{Beam, Item, Set};

pub type Count = Wrapping<u16>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum)]
pub enum Supply {
    Energy,
    Reserve,
    Missiles,
    SuperMissiles,
    PowerBombs,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReserveMode {
    #[default]
    NoTank,
    Automatic,
    Manual,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pickup {
    Item(Item),
    Beam(Beam),
    Tank { supply: Supply, amount: Count },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Supplies(pub EnumMap<Supply, Count>);

impl Default for Supplies {
    fn default() -> Self {
        Self(enum_map! {
            Supply::Energy => NEW_FILE_ENERGY,
            Supply::Reserve => EMPTY,
            Supply::Missiles => EMPTY,
            Supply::SuperMissiles => EMPTY,
            Supply::PowerBombs => EMPTY,
        })
    }
}

const NEW_FILE_ENERGY: Count = Wrapping(99);
const EMPTY: Count = Wrapping(0);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Inventory {
    pub items: Set<Item>,
    pub items_switched_on: Set<Item>,
    pub beams: Set<Beam>,
    pub beams_switched_on: Set<Beam>,
    pub capacity: Supplies,
    pub held: Supplies,
    pub reserve_mode: ReserveMode,
}

impl Inventory {
    pub(crate) fn take(&mut self, pickup: Pickup, switches_off: &EnumMap<Beam, Vec<Beam>>) {
        // Spec: TakingItems.
        match pickup {
            Pickup::Item(item) => {
                self.items[item] = true;
                self.items_switched_on[item] = true;
            }
            Pickup::Beam(beam) => {
                for &other in &switches_off[beam] {
                    self.beams_switched_on[other] = false;
                }
                self.beams[beam] = true;
                self.beams_switched_on[beam] = true;
            }
            Pickup::Tank { supply, amount } => self.take_tank(supply, amount),
        }
    }

    fn take_tank(&mut self, supply: Supply, amount: Count) {
        self.capacity.0[supply] += amount;
        match supply {
            Supply::Energy => self.held.0[supply] = self.capacity.0[supply],
            Supply::Reserve if self.reserve_mode == ReserveMode::NoTank => {
                self.reserve_mode = ReserveMode::Automatic;
            }
            Supply::Reserve => {}
            Supply::Missiles | Supply::SuperMissiles | Supply::PowerBombs => {
                self.held.0[supply] += amount;
            }
        }
    }
}
