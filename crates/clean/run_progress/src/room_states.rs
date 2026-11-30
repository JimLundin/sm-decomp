use types::{Area, BossKind, Entrance, Event, Item, Members, Set};

use crate::inventory::Supply;
use crate::progress::Progress;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Condition {
    Happened(Event),
    Defeated(Set<BossKind>),
    Has(Item),
    MorphBallAndMissiles,
    PowerBombs,
    EnteredBy(Entrance),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EnteredRoom {
    pub area: Area,
    pub entered_by: Option<Entrance>,
}

impl Condition {
    fn holds(self, progress: &Progress, room: EnteredRoom) -> bool {
        let inventory = &progress.inventory;
        let has_any = |supply| inventory.capacity.0[supply].0 != 0;
        match self {
            Self::Happened(event) => progress.events[event],
            Self::Defeated(kinds) => progress.defeated[room.area].intersects(&kinds),
            Self::Has(item) => inventory.items[item],
            Self::MorphBallAndMissiles => {
                inventory.items[Item::MorphBall] && has_any(Supply::Missiles)
            }
            Self::PowerBombs => has_any(Supply::PowerBombs),
            Self::EnteredBy(entrance) => room.entered_by == Some(entrance),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoomStates<'a> {
    pub conditional: &'a [Condition],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Version {
    Conditional(usize),
    Default,
}

impl RoomStates<'_> {
    #[must_use]
    pub fn choose(&self, progress: &Progress, room: EnteredRoom) -> Version {
        self.conditional
            .iter()
            .position(|&condition| condition.holds(progress, room))
            .map_or(Version::Default, Version::Conditional)
    }
}
