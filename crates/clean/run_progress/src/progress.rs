use core::num;
use std::collections::BTreeSet;

use enum_map::EnumMap;
use serde::{Deserialize, Serialize};
use types::{Area, BossKind, DoorId, Event, LocationId, Set, StationId, bounded_quantity};

use crate::inventory::Inventory;
use crate::places::{MapStatus, Remembered};

pub type Count = num::Wrapping<u16>;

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

/// The run's inventory and remembered world state, checkpointed as a whole.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Progress {
    pub inventory: Inventory,
    pub events: Set<Event>,
    pub zebetites: ZebetiteCount,
    pub defeated: EnumMap<Area, Set<BossKind>>,
    pub emptied: Remembered<LocationId>,
    pub opened: Remembered<DoorId>,
    pub maps: EnumMap<Area, MapStatus>,
    pub stations: EnumMap<Area, BTreeSet<StationId>>,
    /// Counts every placement, including previously taken items, and wraps at 65536.
    pub items_placed: Count,
}
