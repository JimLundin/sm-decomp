use enum_map::EnumMap;
use serde::{Deserialize, Serialize};
use types::bounded::add_words;
use types::supplies::{Ammo, Reserve, ReserveMode, Stock, Supplies};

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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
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
                ammunition: EnumMap::default(),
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
        self.supplies = with_tank(self.supplies, supply, amount);
        match supply {
            Supply::Energy => Some(self.supplies.energy_capacity),
            Supply::Reserve | Supply::Ammo(_) => None,
        }
    }
}

fn with_tank(supplies: Supplies, supply: Supply, amount: u16) -> Supplies {
    match supply {
        Supply::Energy => Supplies {
            energy_capacity: grow_capacity(supplies.energy_capacity, amount),
            ..supplies
        },
        Supply::Reserve => Supplies {
            reserve: reserve_with_tank(supplies.reserve, amount),
            ..supplies
        },
        Supply::Ammo(ammo) => Supplies {
            ammunition: supplies
                .ammunition
                .map(|kind, stock| stock_with_tank(stock, kind, ammo, amount)),
            ..supplies
        },
    }
}

fn stock_with_tank(stock: Stock, kind: Ammo, tank: Ammo, amount: u16) -> Stock {
    if kind == tank {
        Stock {
            capacity: add_words(stock.capacity, amount).value.get(),
            count: add_words(stock.count, amount).value.get(),
        }
    } else {
        stock
    }
}

fn reserve_with_tank(
    Reserve {
        energy,
        capacity,
        mode,
    }: Reserve,
    amount: u16,
) -> Reserve {
    Reserve {
        energy,
        capacity: grow_capacity(capacity, amount),
        mode: match mode {
            ReserveMode::NoTank | ReserveMode::Automatic => ReserveMode::Automatic,
            ReserveMode::Manual => ReserveMode::Manual,
        },
    }
}

fn grow_capacity(capacity: WholeEnergy, amount: u16) -> WholeEnergy {
    WholeEnergy::new(capacity.get().saturating_add(amount)).unwrap_or(WholeEnergy::MAX)
}
