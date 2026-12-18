use serde::{Deserialize, Serialize};
use types::supplies::Ammo;
use types::{Area, BossKind, DoorwayId, Event, Item, Members, Set};

use crate::progress::state::Progress;
use crate::progress::supply::{Capacity, Supply};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum Condition {
    Happened(Event),
    Defeated(Set<BossKind>),
    Has(Item),
    MorphBallAndMissiles,
    PowerBombs,
    EnteredBy(DoorwayId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EnteredRoom {
    pub area: Area,
    pub entered_by: Option<DoorwayId>,
}

impl Condition {
    fn holds(self, progress: &Progress, room: EnteredRoom) -> bool {
        let inventory = &progress.inventory;
        let has_capacity = |ammo| inventory.supplies.capacity(Supply::Ammo(ammo)) != 0;
        match self {
            Self::Happened(event) => progress.events[event],
            Self::Defeated(kinds) => progress.defeated[room.area].intersects(&kinds),
            Self::Has(item) => inventory.items[item],
            Self::MorphBallAndMissiles => {
                inventory.items[Item::MorphBall] && has_capacity(Ammo::Missiles)
            }
            Self::PowerBombs => has_capacity(Ammo::PowerBombs),
            Self::EnteredBy(entrance) => room.entered_by == Some(entrance),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoomStates<'a> {
    pub conditional: &'a [Condition],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Version {
    Conditional(usize),
    Default,
}

impl RoomStates<'_> {
    #[must_use]
    pub fn choose(&self, progress: &Progress, room: EnteredRoom) -> Version {
        let first_holding = self
            .conditional
            .iter()
            .position(|&condition| condition.holds(progress, room));
        let Some(index) = first_holding else {
            return Version::Default;
        };
        Version::Conditional(index)
    }
}
