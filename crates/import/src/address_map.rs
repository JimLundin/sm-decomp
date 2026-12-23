use crate::rom::RomAddress;
use crate::room::{Room, StateIndex};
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

#[derive(Clone, Debug, PartialEq, Eq)]
struct AddressEntry {
    location: Location,
    address: RomAddress,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AddressMap {
    entries: Vec<AddressEntry>,
}

impl AddressMap {
    pub fn insert(&mut self, location: Location, address: RomAddress) {
        self.entries.push(AddressEntry { location, address });
    }

    pub(crate) fn record_room(&mut self, id: RoomId, room: &Room) {
        let headers = [
            AddressEntry {
                location: Location::RoomHeader(id),
                address: room.key.0,
            },
            AddressEntry {
                location: Location::DoorList(id),
                address: room.doors.at,
            },
        ];
        self.entries.extend(
            headers
                .into_iter()
                .chain(room.states().flat_map(|(index, state)| {
                    let entry = |part, address| AddressEntry {
                        location: Location::State(id, index, part),
                        address,
                    };
                    [
                        entry(StatePart::Header, state.at),
                        entry(StatePart::LevelData, state.level.at),
                        entry(StatePart::Fx, state.fx),
                        entry(StatePart::EnemyPopulation, state.enemy_population),
                        entry(StatePart::EnemySet, state.enemy_set),
                        entry(StatePart::Scroll, state.scroll),
                        entry(StatePart::PlmPopulation, state.plm_population),
                        entry(StatePart::LibraryBackground, state.library_background),
                    ]
                })),
        );
    }

    #[must_use]
    pub fn get(&self, location: Location) -> Option<RomAddress> {
        self.entries
            .iter()
            .find(|entry| entry.location == location)
            .map(|entry| entry.address)
    }

    pub fn iter(&self) -> impl Iterator<Item = (Location, RomAddress)> + '_ {
        self.entries
            .iter()
            .map(|entry| (entry.location, entry.address))
    }
}
