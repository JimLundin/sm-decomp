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

fn state_entries(room: &Room, id: RoomId, index: StateIndex) -> Option<[AddressEntry; 8]> {
    let state = room.state(index)?;
    let entry = |part, address| AddressEntry {
        location: Location::State(id, index, part),
        address,
    };
    Some([
        entry(StatePart::Header, state.at),
        entry(StatePart::LevelData, state.level.at),
        entry(StatePart::Fx, state.fx),
        entry(StatePart::EnemyPopulation, state.enemy_population),
        entry(StatePart::EnemySet, state.enemy_set),
        entry(StatePart::Scroll, state.scroll),
        entry(StatePart::PlmPopulation, state.plm_population),
        entry(StatePart::LibraryBackground, state.library_background),
    ])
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
        let data::room::RoomKey(header) = room.key;
        let headers = [
            AddressEntry {
                location: Location::RoomHeader(id),
                address: header,
            },
            AddressEntry {
                location: Location::DoorList(id),
                address: room.doors.at,
            },
        ];
        self.entries.extend(
            headers.into_iter().chain(
                (0..=u8::MAX)
                    .map(StateIndex)
                    .map_while(|index| state_entries(room, id, index))
                    .flatten(),
            ),
        );
    }

    #[must_use]
    pub fn get(&self, location: Location) -> Option<RomAddress> {
        self.entries
            .iter()
            .find(|entry| entry.location == location)
            .map(|entry| entry.address)
    }
}
