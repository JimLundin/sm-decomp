use core::num;
use std::collections::BTreeSet;

use enum_map::EnumMap;
use serde::{Deserialize, Serialize};
use types::{Area, BossKind, Event, Set, StationId, bounded_quantity};

use crate::progress::inventory::Inventory;
use crate::progress::places::{DoorId, LocationId, MapStatus, Remembered};

bounded_quantity! {
    pub struct ZebetiteCount(Bounded<u16, 0, 4>) as u16;
}

impl ZebetiteCount {
    pub const NONE: Self = Self(types::bounded::Bounded::LOWEST);
    pub const ALL: Self = Self(types::bounded::Bounded::HIGHEST);

    pub(crate) const fn destroyed_one(self) -> Self {
        Self(self.0.saturating_successor())
    }
}

impl Default for ZebetiteCount {
    fn default() -> Self {
        Self::NONE
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Progress {
    pub inventory: Inventory,
    pub events: Set<Event>,
    pub zebetites: ZebetiteCount,
    pub defeated: EnumMap<Area, Set<BossKind>>,
    pub emptied: Remembered<LocationId>,
    pub opened: Remembered<DoorId>,
    pub maps: EnumMap<Area, MapStatus>,
    pub stations: EnumMap<Area, BTreeSet<StationId>>,
    pub items_placed: num::Wrapping<u16>,
}

impl Default for Progress {
    fn default() -> Self {
        Self {
            inventory: Inventory::default(),
            events: Set::default(),
            zebetites: ZebetiteCount::NONE,
            defeated: EnumMap::default(),
            emptied: Remembered::default(),
            opened: Remembered::default(),
            maps: EnumMap::from_fn(|_| MapStatus::Unmapped),
            stations: EnumMap::default(),
            items_placed: num::Wrapping(0),
        }
    }
}
