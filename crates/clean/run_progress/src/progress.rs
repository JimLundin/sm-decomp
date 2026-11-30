use std::collections::BTreeSet;

use enum_map::EnumMap;
use types::{Area, BossKind, DoorId, Event, LocationId, Set, StationId};

use crate::inventory::{Count, Inventory};
use crate::places::{MapStatus, Remembered};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    pub inventory: Inventory,
    pub events: Set<Event>,
    pub zebetites: Count,
    pub defeated: EnumMap<Area, Set<BossKind>>,
    pub emptied: Remembered<LocationId>,
    pub opened: Remembered<DoorId>,
    pub maps: EnumMap<Area, MapStatus>,
    pub stations: EnumMap<Area, BTreeSet<StationId>>,
    pub items_placed: Count,
}
