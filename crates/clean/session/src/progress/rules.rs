use core::num;

use crate::progress::supply::Supply;
use enum_map::EnumMap;
use types::Beam;

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Rules {
    pub switches_off: EnumMap<Beam, Vec<Beam>>,
    pub divisors: EnumMap<Supply, num::NonZeroU16>,
}

impl Rules {
    #[must_use]
    pub fn reference() -> Self {
        Self {
            switches_off: EnumMap::from_fn(reference_switches_off),
            divisors: EnumMap::from_fn(reference_divisor),
        }
    }
}

fn reference_switches_off(beam: Beam) -> Vec<Beam> {
    match beam {
        Beam::Charge | Beam::Ice | Beam::Wave => Vec::new(),
        Beam::Plasma => Vec::from([Beam::Spazer]),
        Beam::Spazer => Vec::from([Beam::Plasma]),
    }
}

const fn reference_divisor(supply: Supply) -> num::NonZeroU16 {
    match supply {
        Supply::Energy | Supply::Reserve => BY_TANK,

        Supply::Ammo(_) => BY_AMMO,
    }
}

const TANK_DIVISOR: u16 = 100;
const AMMO_DIVISOR: u16 = 5;
const BY_TANK: num::NonZeroU16 = num::NonZeroU16::new(TANK_DIVISOR).expect("TANK_DIVISOR isn't 0");
const BY_AMMO: num::NonZeroU16 = num::NonZeroU16::new(AMMO_DIVISOR).expect("AMMO_DIVISOR isn't 0");

impl Default for Rules {
    fn default() -> Self {
        Self::reference()
    }
}
