pub use crate::address_map::{AddressMap, Location, StatePart};
use crate::level::{Level, decode as decode_level, scroll_areas};
use crate::plm::{DecodedPopulation, ScrollLists, population};
use crate::reader::{Reader, Refused, Why};
use crate::rom::{Lorom, RomAddress};
use data::level::{BlockKind, ScrollArea};
use data::plm::PlmPopulation;
use data::room::{
    Area, BossKind, DOOR_BANK, Event, MapPosition, ROOM_BANK, RoomKey, Screens, Scrollers, Set,
    event,
};
use rooms::loader::RoomId;

const BANK_ROM: u16 = 0x8000;
const FX_BANK: u8 = 0x83;
const ENEMY_POPULATION_BANK: u8 = 0xa1;
const ENEMY_SET_BANK: u8 = 0xb4;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomMap {
    keys: Vec<RoomKey>,
}

impl RoomMap {
    #[must_use]
    pub fn new(keys: Vec<RoomKey>) -> Option<Self> {
        let distinct = keys
            .iter()
            .enumerate()
            .all(|(index, key)| !keys.iter().take(index).any(|earlier| earlier == key));
        if !distinct || u16::try_from(keys.len()).is_err() {
            None
        } else {
            Some(Self { keys })
        }
    }

    #[must_use]
    pub fn id(&self, key: RoomKey) -> Option<RoomId> {
        self.keys
            .iter()
            .position(|&known| known == key)
            .and_then(|index| u16::try_from(index).ok())
            .map(RoomId)
    }

    #[must_use]
    pub fn key(&self, id: RoomId) -> Option<RoomKey> {
        self.keys.get(usize::from(id.0)).copied()
    }

    pub fn iter(&self) -> impl Iterator<Item = (RoomKey, RoomId)> + '_ {
        self.keys
            .iter()
            .zip(0..u16::MAX)
            .map(|(&key, id)| (key, RoomId(id)))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct BossBits(pub u8);

const BOSS_KINDS: [(u8, BossKind); 3] = [
    (1, BossKind::MainBoss),
    (2, BossKind::MiniBoss),
    (4, BossKind::Torizo),
];

impl BossBits {
    pub const MAIN_BOSS: Self = Self(1);

    #[must_use]
    pub fn kinds(self) -> Option<Set<BossKind>> {
        let known = BOSS_KINDS.iter().fold(0, |all, &(bit, _)| all | bit);
        if self.0 & !known != 0 {
            return None;
        }
        Some(
            BOSS_KINDS
                .into_iter()
                .filter(|&(bit, _)| self.0 & bit != 0)
                .map(|(_, kind)| kind)
                .collect(),
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Condition {
    Door(RomAddress),
    MainAreaBossDead,
    Event(Event),
    BossDead(BossBits),
    MorphBall,
    MorphBallAndMissiles,
    PowerBombs,
    SpeedBooster,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StateIndex(pub u8);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Music {
    pub data: u8,
    pub track: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LevelData {
    pub at: RomAddress,
    pub bytes: Vec<u8>,
}

impl LevelData {
    #[must_use]
    pub const fn layer1_bytes(&self) -> Option<u16> {
        let [low, high, ..] = self.bytes.as_slice() else {
            return None;
        };
        Some(u16::from_le_bytes([*low, *high]))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomState {
    pub at: RomAddress,
    pub level: LevelData,
    pub layers: Level,
    pub tileset: u8,
    pub music: Music,
    pub fx: RomAddress,
    pub enemy_population: RomAddress,
    pub enemy_set: RomAddress,
    pub layer2_scroll: [u8; 2],
    pub scroll: RomAddress,
    pub scroll_areas: Vec<ScrollArea>,
    pub special_xray_blocks: RomAddress,
    pub main_code: RomAddress,
    pub plm_population: RomAddress,
    pub plms: PlmPopulation,
    pub scroll_lists: ScrollLists,
    pub library_background: RomAddress,
    pub setup_code: RomAddress,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConditionalState {
    pub condition: Condition,
    pub state: RoomState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Door {
    ToRoom(RoomKey),
    Nowhere,
    HeaderInRam(u16),
}

impl Door {
    #[must_use]
    pub const fn leading_to(destination: u16) -> Self {
        if destination >= BANK_ROM {
            Self::ToRoom(RoomKey::from_room_pointer(destination))
        } else {
            Self::Nowhere
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DoorList {
    pub at: RomAddress,
    pub doors: Vec<Door>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Room {
    pub key: RoomKey,
    pub index: u8,
    pub area: Area,
    pub map_position: MapPosition,
    pub size: Screens,
    pub scrollers: Scrollers,
    pub cre: u8,
    pub doors: DoorList,
    pub conditional: Vec<ConditionalState>,
    pub default: RoomState,
}

impl Room {
    #[must_use]
    pub fn state(&self, index: StateIndex) -> Option<&RoomState> {
        let position = usize::from(index.0);
        if position == self.conditional.len() {
            return Some(&self.default);
        }
        self.conditional.get(position).map(|entry| &entry.state)
    }

    pub fn states(&self) -> impl Iterator<Item = (StateIndex, &RoomState)> + '_ {
        self.conditional
            .iter()
            .map(|entry| &entry.state)
            .chain(core::iter::once(&self.default))
            .zip(0..=u8::MAX)
            .map(|(state, index)| (StateIndex(index), state))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rooms {
    map: RoomMap,
    rooms: Vec<Room>,
}

impl Rooms {
    pub fn load(rom: Lorom<'_>, keys: &[RoomKey]) -> Result<(Self, AddressMap), Refused> {
        let map =
            RoomMap::new(keys.to_vec()).ok_or_else(|| Refused::new("room list", Why::Layout))?;
        let mut addresses = AddressMap::default();
        let rooms = map
            .iter()
            .map(|(key, id)| {
                let decoded = decode(rom, key)?;
                record(&mut addresses, id, &decoded);
                Ok(decoded)
            })
            .collect::<Result<Vec<Room>, Refused>>()?;
        Ok((Self { map, rooms }, addresses))
    }

    #[must_use]
    pub const fn map(&self) -> &RoomMap {
        &self.map
    }

    #[must_use]
    pub fn get(&self, id: RoomId) -> Option<&Room> {
        self.rooms.get(usize::from(id.0))
    }
}

fn record(addresses: &mut AddressMap, id: RoomId, room: &Room) {
    let room_parts = [
        (Location::RoomHeader(id), room.key.0),
        (Location::DoorList(id), room.doors.at),
    ];
    addresses.extend(
        room_parts
            .into_iter()
            .chain(room.states().flat_map(|(index, state)| {
                [
                    (StatePart::Header, state.at),
                    (StatePart::LevelData, state.level.at),
                    (StatePart::Fx, state.fx),
                    (StatePart::EnemyPopulation, state.enemy_population),
                    (StatePart::EnemySet, state.enemy_set),
                    (StatePart::Scroll, state.scroll),
                    (StatePart::PlmPopulation, state.plm_population),
                    (StatePart::LibraryBackground, state.library_background),
                ]
                .map(|(part, address)| (Location::State(id, index, part), address))
            })),
    );
}

struct Cursor<'a> {
    read: Reader<'a>,
    at: RomAddress,
}

impl Cursor<'_> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N], Refused> {
        let bytes = self.read.array(self.at)?;
        self.at = self.read.advance(self.at, N)?;
        Ok(bytes)
    }

    fn byte(&mut self) -> Result<u8, Refused> {
        let [byte] = self.take()?;
        Ok(byte)
    }

    fn next_word(&mut self) -> Result<u16, Refused> {
        let word = self.read.word(self.at)?;
        self.at = self.read.advance(self.at, 2)?;
        Ok(word)
    }

    fn pointer(&mut self, bank: u8) -> Result<RomAddress, Refused> {
        Ok(RomAddress::new(bank, self.next_word()?))
    }
}

pub fn decode(rom: Lorom<'_>, key: RoomKey) -> Result<Room, Refused> {
    read_room(rom, key).map_err(|error| error.in_record(&format!("room {key:?}")))
}

fn read_room(rom: Lorom<'_>, key: RoomKey) -> Result<Room, Refused> {
    let read = Reader::new(rom, "header");
    let mut reader = Cursor { read, at: key.0 };
    let [index, area, x, y, width, height, up, down, cre] = reader.take()?;
    let size = Screens { width, height };
    let region = Area::try_from(area).map_err(|_| read.refused(Why::Unknown))?;
    let doors = reader.pointer(ROOM_BANK)?;
    let mut conditional = Vec::new();
    reader.read = read.record("state condition");
    while let Some(condition) = condition(&mut reader)? {
        let at = reader.pointer(ROOM_BANK)?;
        let state = state(rom, at, size).map_err(|error| {
            error.in_record(&format!("conditional state {}", conditional.len()))
        })?;
        conditional.push(ConditionalState { condition, state });
    }
    if u8::try_from(conditional.len()).is_err() {
        return Err(Refused::new("states", Why::Range));
    }
    let default = state(rom, reader.at, size).map_err(|error| error.in_record("default state"))?;
    let states = conditional
        .iter()
        .map(|entry| &entry.state)
        .chain(core::iter::once(&default));
    let door_entries = door_list(rom, doors, states)?;
    Ok(Room {
        key,
        index,
        area: region,
        map_position: MapPosition { x, y },
        size,
        scrollers: Scrollers { up, down },
        cre,
        doors: door_entries,
        conditional,
        default,
    })
}

fn door_list<'a>(
    rom: Lorom<'_>,
    at: RomAddress,
    states: impl Iterator<Item = &'a RoomState>,
) -> Result<DoorList, Refused> {
    let named = states
        .flat_map(|state| &state.layers.layer1)
        .filter_map(|block| {
            if let BlockKind::Door(index) = block.kind {
                Some(usize::from(index.door.0))
            } else {
                None
            }
        })
        .max();
    let count = named.into_iter().map(|last| last.saturating_add(1)).sum();
    let read = Reader::new(rom, "door list");
    let mut list = Cursor { read, at };
    let doors = (0..count)
        .map(|_| {
            let header = list.pointer(DOOR_BANK)?;
            if header.offset < BANK_ROM {
                return Ok(Door::HeaderInRam(header.offset));
            }
            let destination = Cursor {
                read: read.record("door destination"),
                at: header,
            }
            .next_word()?;
            Ok(Door::leading_to(destination))
        })
        .collect::<Result<Vec<Door>, Refused>>()?;
    Ok(DoorList { at, doors })
}

struct DecodedLevel {
    data: LevelData,
    layers: Level,
}

fn level(rom: Lorom<'_>, at: RomAddress) -> Result<DecodedLevel, Refused> {
    let read = Reader::new(rom, "level data");
    let level = LevelData {
        at,
        bytes: read.decompressed(at)?,
    };
    let layers = decode_level(&level.bytes)?;
    Ok(DecodedLevel {
        data: level,
        layers,
    })
}

fn condition(reader: &mut Cursor<'_>) -> Result<Option<Condition>, Refused> {
    let condition = match reader.next_word()? {
        0xe5e6 => return Ok(None),
        0xe5eb => Condition::Door(reader.pointer(DOOR_BANK)?),
        0xe5ff => Condition::MainAreaBossDead,
        0xe612 => {
            let number = reader.byte()?;
            Condition::Event(event(number).ok_or_else(|| reader.read.refused(Why::Unknown))?)
        }
        0xe629 => Condition::BossDead(BossBits(reader.byte()?)),
        0xe640 => Condition::MorphBall,
        0xe652 => Condition::MorphBallAndMissiles,
        0xe669 => Condition::PowerBombs,
        0xe678 => Condition::SpeedBooster,
        _ => return Err(reader.read.refused(Why::Unknown)),
    };
    Ok(Some(condition))
}

fn state(rom: Lorom<'_>, at: RomAddress, size: Screens) -> Result<RoomState, Refused> {
    let read = Reader::new(rom, "state header");
    let mut reader = Cursor { read, at };
    let [
        level_low,
        level_high,
        level_bank,
        tileset,
        music_data,
        music_track,
    ] = reader.take()?;
    let fx = reader.pointer(FX_BANK)?;
    let enemy_population = reader.pointer(ENEMY_POPULATION_BANK)?;
    let enemy_set = reader.pointer(ENEMY_SET_BANK)?;
    let layer2_scroll = reader.take()?;
    let scroll = reader.pointer(ROOM_BANK)?;
    let special_xray_blocks = reader.pointer(ROOM_BANK)?;
    let main_code = reader.pointer(ROOM_BANK)?;
    let plm_population = reader.pointer(ROOM_BANK)?;
    let library_background = reader.pointer(ROOM_BANK)?;
    let setup_code = reader.pointer(ROOM_BANK)?;
    let level_at = crate::rom::address_from_long([level_low, level_high, level_bank]);
    let DecodedPopulation { plms, scroll_lists } = population(rom, plm_population)?;
    let DecodedLevel {
        data: level,
        layers,
    } = level(rom, level_at)?;
    let scroll_areas = scroll_areas(rom, scroll, size)?;
    Ok(RoomState {
        at,
        level,
        layers,
        tileset,
        music: Music {
            data: music_data,
            track: music_track,
        },
        fx,
        enemy_population,
        enemy_set,
        layer2_scroll,
        scroll,
        scroll_areas,
        special_xray_blocks,
        main_code,
        plm_population,
        plms,
        scroll_lists,
        library_background,
        setup_code,
    })
}

#[cfg(test)]
mod tests;
