use enum_map::Enum;
use serde::{Deserialize, Serialize};
use types::supplies::{Ammo, Supplies};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, Serialize, Deserialize)]
pub enum Supply {
    Energy,
    Reserve,
    Ammo(Ammo),
}

impl Supply {
    pub(crate) fn capacity(self, supplies: &Supplies) -> u16 {
        match self {
            Self::Energy => supplies.energy_capacity.get(),
            Self::Reserve => supplies.reserve.capacity.get(),
            Self::Ammo(ammo) => supplies.ammunition[ammo].capacity,
        }
    }
}
