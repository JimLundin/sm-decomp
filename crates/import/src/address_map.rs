use crate::rom::RomAddress;
use crate::room::StateIndex;
use rooms::loader::RoomId;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StatePart {
    Header,
    LevelData,
    Fx,
    EnemyPopulation,
    EnemySet,
    Scroll,
    PlmPopulation,
    LibraryBackground,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Location {
    RoomHeader(RoomId),
    DoorList(RoomId),
    State(RoomId, StateIndex, StatePart),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AddressMap {
    entries: Vec<(Location, RomAddress)>,
}

impl AddressMap {
    pub fn insert(&mut self, location: Location, address: RomAddress) {
        self.entries.push((location, address));
    }

    pub(crate) fn extend(&mut self, entries: impl IntoIterator<Item = (Location, RomAddress)>) {
        self.entries.extend(entries);
    }

    #[must_use]
    pub fn get(&self, location: Location) -> Option<RomAddress> {
        self.entries
            .iter()
            .find(|(known, _)| *known == location)
            .map(|&(_, address)| address)
    }

    pub fn iter(&self) -> impl Iterator<Item = (Location, RomAddress)> + '_ {
        self.entries.iter().copied()
    }
}
