use enum_map::{EnumMap, enum_map};
use serde::{Deserialize, Serialize};
use types::supplies::{Reserve, ReserveMode, Stock, Supplies};

use crate::progress::supply::Supply;
use types::{Beam, Item, Set, WholeEnergy};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pickup {
    Item(Item),
    Beam(Beam),
    Tank { supply: Supply, amount: u16 },
}

const STARTING_CAPACITY: u16 = 99;
const NEW_FILE_ENERGY: WholeEnergy =
    WholeEnergy::new(STARTING_CAPACITY).expect("new file energy fits");

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Inventory {
    pub items: Set<Item>,
    pub items_switched_on: Set<Item>,
    pub beams: Set<Beam>,
    pub beams_switched_on: Set<Beam>,
    pub supplies: Supplies,
}

impl Default for Inventory {
    fn default() -> Self {
        Self {
            items: Set::default(),
            items_switched_on: Set::default(),
            beams: Set::default(),
            beams_switched_on: Set::default(),
            supplies: Supplies {
                energy_capacity: NEW_FILE_ENERGY,
                reserve: Reserve {
                    energy: WholeEnergy::ZERO,
                    capacity: WholeEnergy::ZERO,
                    mode: ReserveMode::NoTank,
                },
                ammunition: enum_map! { _ => Stock::EMPTY },
            },
        }
    }
}

impl Inventory {
    pub(crate) fn take(
        &mut self,
        pickup: Pickup,
        switches_off: &EnumMap<Beam, Vec<Beam>>,
    ) -> Option<WholeEnergy> {
        match pickup {
            Pickup::Item(item) => {
                self.items.insert(item);
                self.items_switched_on.insert(item);
                None
            }
            Pickup::Beam(beam) => {
                self.take_beam(beam, &switches_off[beam]);
                None
            }
            Pickup::Tank { supply, amount } => self.take_tank(supply, amount),
        }
    }

    fn take_beam(&mut self, beam: Beam, switched_off: &[Beam]) {
        for &other in switched_off {
            self.beams_switched_on.remove(other);
        }
        self.beams.insert(beam);
        self.beams_switched_on.insert(beam);
    }

    fn take_tank(&mut self, supply: Supply, amount: u16) -> Option<WholeEnergy> {
        let supplies = &mut self.supplies;
        match supply {
            Supply::Energy => {
                supplies.energy_capacity = grow_capacity(supplies.energy_capacity, amount);
                Some(supplies.energy_capacity)
            }
            Supply::Reserve => {
                take_reserve_tank(&mut supplies.reserve, amount);
                None
            }
            Supply::Ammo(ammo) => {
                let stock = &mut supplies.ammunition[ammo];
                stock.capacity = stock.capacity.wrapping_add(amount);
                stock.count = stock.count.wrapping_add(amount);
                None
            }
        }
    }
}

fn take_reserve_tank(reserve: &mut Reserve, amount: u16) {
    reserve.capacity = grow_capacity(reserve.capacity, amount);
    reserve.mode = match reserve.mode {
        ReserveMode::NoTank => ReserveMode::Automatic,
        mode @ (ReserveMode::Automatic | ReserveMode::Manual) => mode,
    };
}

fn grow_capacity(capacity: WholeEnergy, amount: u16) -> WholeEnergy {
    WholeEnergy::new(capacity.get().saturating_add(amount)).unwrap_or(WholeEnergy::MAX)
}
