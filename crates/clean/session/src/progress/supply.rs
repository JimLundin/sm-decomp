use enum_map::Enum;
use serde::{Deserialize, Serialize};
use types::supplies::{Ammo, Supplies};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, Serialize, Deserialize)]
pub enum Supply {
    Energy,
    Reserve,
    Ammo(Ammo),
}

pub(crate) trait Capacity {
    fn capacity(&self, supply: Supply) -> u16;
}

impl Capacity for Supplies {
    fn capacity(&self, supply: Supply) -> u16 {
        match supply {
            Supply::Energy => self.energy_capacity.get(),
            Supply::Reserve => self.reserve.capacity.get(),
            Supply::Ammo(ammo) => self.ammunition[ammo].capacity,
        }
    }
}
