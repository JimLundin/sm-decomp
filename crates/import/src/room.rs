pub use crate::address_map::{AddressMap, Location, StatePart};
use crate::level::{Level, scroll_areas};
use crate::plm::{DecodedPopulation, ScrollLists, population};
use crate::reader::{Reader, Refused, Why};
use crate::rom::{Lorom, RomAddress};
use data::level::{BlockKind, ScrollArea};
use data::plm::PlmPopulation;
use data::room::{Area, BossKind, Event, MapPosition, Screens, Scrollers, Set, event};
use rooms::loader::RoomId;
use types::room_cell::{DoorMark, DoorPlace};

pub const ROOM_BANK: u8 = 0x8f;
pub const DOOR_BANK: u8 = 0x83;

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub struct RoomKey(pub RomAddress);

impl RoomKey {
    pub const MORPH_BALL_ROOM: Self = Self::from_room_pointer(0x9e9f);

    #[must_use]
    pub const fn from_room_pointer(pointer: u16) -> Self {
        Self(RomAddress::new(ROOM_BANK, pointer))
    }

    #[must_use]
    pub const fn room_pointer(self) -> Option<u16> {
        match self.0.bank {
            ROOM_BANK => Some(self.0.offset),
            _ => None,
        }
    }
}

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub struct DoorKey(pub RomAddress);

impl DoorKey {
    #[must_use]
    pub const fn from_door_pointer(pointer: u16) -> Self {
        Self(RomAddress::new(DOOR_BANK, pointer))
    }
}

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
        if crate::has_ordinal_keys(&keys) {
            Some(Self { keys })
        } else {
            None
        }
    }

    #[must_use]
    pub fn id(&self, key: RoomKey) -> Option<RoomId> {
        self.iter().find(|room| room.key == key).map(|room| room.id)
    }

    #[must_use]
    pub fn key(&self, RoomId(index): RoomId) -> Option<RoomKey> {
        self.keys.get(usize::from(index)).copied()
    }

    pub fn iter(&self) -> impl Iterator<Item = MappedRoom> + '_ {
        self.keys
            .iter()
            .zip(0..u16::MAX)
            .map(|(&key, id)| MappedRoom {
                key,
                id: RoomId(id),
            })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MappedRoom {
    pub key: RoomKey,
    pub id: RoomId,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct BossBits(pub u8);

#[derive(Clone, Copy)]
struct BossFlag {
    bit: u8,
    kind: BossKind,
}

const BOSS_KINDS: [BossFlag; 3] = [
    BossFlag {
        bit: 1,
        kind: BossKind::MainBoss,
    },
    BossFlag {
        bit: 2,
        kind: BossKind::MiniBoss,
    },
    BossFlag {
        bit: 4,
        kind: BossKind::Torizo,
    },
];

impl BossBits {
    pub const MAIN_BOSS: Self = Self(1);

    #[must_use]
    pub fn kinds(self) -> Option<Set<BossKind>> {
        let known = BOSS_KINDS.iter().fold(0, |all, row| all | row.bit);
        if self.0 & !known != 0 {
            None
        } else {
            Some(
                BOSS_KINDS
                    .into_iter()
                    .filter(|row| self.0 & row.bit != 0)
                    .map(|row| row.kind)
                    .collect(),
            )
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Condition {
    Door(RomAddress),
    AreaBossDead,
    Event(Event),
    BossDead(BossBits),
    MorphBall,
    MorphWithMissiles,
    PowerBombs,
    SpeedBooster,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StateIndex(pub u8);

impl StateIndex {
    #[must_use]
    pub fn position(self) -> usize {
        usize::from(self.0)
    }
}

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
        let &[low, high, ..] = self.bytes.as_slice() else {
            return None;
        };
        Some(u16::from_le_bytes([low, high]))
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
        let position = index.position();
        if position == self.conditional.len() {
            Some(&self.default)
        } else {
            self.conditional.get(position).map(|entry| &entry.state)
        }
    }

    #[must_use]
    pub fn states(&self) -> Vec<&RoomState> {
        self.conditional
            .iter()
            .map(|entry| &entry.state)
            .chain(core::iter::once(&self.default))
            .collect()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rooms {
    map: RoomMap,
    rooms: Vec<Room>,
}

pub struct LoadedRooms {
    pub rooms: Rooms,
    pub addresses: AddressMap,
}

impl Rooms {
    pub fn load(rom: Lorom<'_>, keys: &[RoomKey]) -> Result<LoadedRooms, Refused> {
        let map =
            RoomMap::new(keys.to_vec()).ok_or_else(|| Refused::new("room list", Why::Layout))?;
        let mut addresses = AddressMap::default();
        let rooms = map
            .iter()
            .map(|room| decode_recorded(rom, room, &mut addresses))
            .collect::<Result<Vec<Room>, Refused>>()?;
        Ok(LoadedRooms {
            rooms: Self { map, rooms },
            addresses,
        })
    }

    #[must_use]
    pub const fn map(&self) -> &RoomMap {
        &self.map
    }

    #[must_use]
    pub fn get(&self, RoomId(index): RoomId) -> Option<&Room> {
        self.rooms.get(usize::from(index))
    }
}

fn decode_recorded(
    rom: Lorom<'_>,
    mapped: MappedRoom,
    addresses: &mut AddressMap,
) -> Result<Room, Refused> {
    let decoded = decode(rom, mapped.key)?;
    addresses.record_room(mapped.id, &decoded);
    Ok(decoded)
}

struct Cursor {
    at: RomAddress,
}

impl Cursor {
    fn take<const N: usize>(&mut self, read: Reader<'_>) -> Result<[u8; N], Refused> {
        let bytes = read.array(self.at)?;
        self.at = read.advance(self.at, N)?;
        Ok(bytes)
    }

    fn byte(&mut self, read: Reader<'_>) -> Result<u8, Refused> {
        let [byte] = self.take(read)?;
        Ok(byte)
    }

    fn next_word(&mut self, read: Reader<'_>) -> Result<u16, Refused> {
        self.take(read).map(u16::from_le_bytes)
    }

    fn pointer(&mut self, read: Reader<'_>, bank: u8) -> Result<RomAddress, Refused> {
        Ok(RomAddress::new(bank, self.next_word(read)?))
    }
}

pub fn decode(rom: Lorom<'_>, key: RoomKey) -> Result<Room, Refused> {
    read_room(rom, key).map_err(|error| error.in_record(&format!("room {key:?}")))
}

fn read_room(rom: Lorom<'_>, key: RoomKey) -> Result<Room, Refused> {
    let read = Reader::new(rom, "header");
    let RoomKey(header_at) = key;
    let mut reader = Cursor { at: header_at };
    let [index, area, x, y, width, height, up, down, cre] = reader.take(read)?;
    let size = Screens { width, height };
    let region = Area::try_from(area).map_err(|_| read.refused(Why::Unknown))?;
    let doors = reader.pointer(read, ROOM_BANK)?;
    let conditions = read.record("state condition");
    let conditional = std::iter::repeat(())
        .scan(&mut reader, |at, ()| conditional_at(at, conditions))
        .enumerate()
        .map(|(position, entry)| conditional_state(rom, size, position, entry))
        .collect::<Result<Vec<ConditionalState>, Refused>>()?;
    let _count = u8::try_from(conditional.len()).map_err(|_| Refused::new("states", Why::Range))?;
    let default = state(rom, reader.at, size).map_err(|error| error.in_record("default state"))?;
    let door_entries = door_list(rom, doors, &conditional, &default)?;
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

struct ConditionalAt {
    condition: Condition,
    at: RomAddress,
}

fn conditional_at(reader: &mut Cursor, read: Reader<'_>) -> Option<Result<ConditionalAt, Refused>> {
    next_conditional(reader, read).transpose()
}

fn next_conditional(
    reader: &mut Cursor,
    read: Reader<'_>,
) -> Result<Option<ConditionalAt>, Refused> {
    let Some(condition) = condition(reader, read)? else {
        return Ok(None);
    };
    let at = reader.pointer(read, ROOM_BANK)?;
    Ok(Some(ConditionalAt { condition, at }))
}

fn conditional_state(
    rom: Lorom<'_>,
    size: Screens,
    index: usize,
    entry: Result<ConditionalAt, Refused>,
) -> Result<ConditionalState, Refused> {
    let ConditionalAt { condition, at } = entry?;
    let state = state(rom, at, size)
        .map_err(|error| error.in_record(&format!("conditional state {index}")))?;
    Ok(ConditionalState { condition, state })
}

fn door_place(block: &data::level::Block) -> Option<usize> {
    let BlockKind::Door(DoorMark {
        door: DoorPlace(door),
        ..
    }) = block.kind
    else {
        return None;
    };
    Some(usize::from(door))
}

fn door_entry(list: &mut Cursor, read: Reader<'_>) -> Result<Door, Refused> {
    let header = list.pointer(read, DOOR_BANK)?;
    if header.offset < BANK_ROM {
        Ok(Door::HeaderInRam(header.offset))
    } else {
        let destination = Cursor { at: header }.next_word(read.record("door destination"))?;
        Ok(Door::leading_to(destination))
    }
}

fn door_list(
    rom: Lorom<'_>,
    at: RomAddress,
    conditional: &[ConditionalState],
    default: &RoomState,
) -> Result<DoorList, Refused> {
    let named = conditional
        .iter()
        .map(|entry| &entry.state)
        .chain(core::iter::once(default))
        .flat_map(|state| &state.layers.layer1)
        .filter_map(door_place)
        .max();
    let count = named.into_iter().map(|last| last.saturating_add(1)).sum();
    let read = Reader::new(rom, "door list");
    let mut list = Cursor { at };
    let doors = (0..count)
        .map(|_| door_entry(&mut list, read))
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
    let layers = crate::level::decode(&level.bytes)?;
    Ok(DecodedLevel {
        data: level,
        layers,
    })
}

fn condition(reader: &mut Cursor, read: Reader<'_>) -> Result<Option<Condition>, Refused> {
    match reader.next_word(read)? {
        0xe5e6 => Ok(None),
        0xe5eb => Ok(Some(Condition::Door(reader.pointer(read, DOOR_BANK)?))),
        0xe5ff => Ok(Some(Condition::AreaBossDead)),
        0xe612 => {
            let number = reader.byte(read)?;
            event(number)
                .map(Condition::Event)
                .map(Some)
                .ok_or_else(|| read.refused(Why::Unknown))
        }
        0xe629 => Ok(Some(Condition::BossDead(BossBits(reader.byte(read)?)))),
        0xe640 => Ok(Some(Condition::MorphBall)),
        0xe652 => Ok(Some(Condition::MorphWithMissiles)),
        0xe669 => Ok(Some(Condition::PowerBombs)),
        0xe678 => Ok(Some(Condition::SpeedBooster)),
        _ => Err(read.refused(Why::Unknown)),
    }
}

struct StateHeader {
    level_at: RomAddress,
    tileset: u8,
    music: Music,
    fx: RomAddress,
    enemy_population: RomAddress,
    enemy_set: RomAddress,
    layer2_scroll: [u8; 2],
    scroll: RomAddress,
    special_xray_blocks: RomAddress,
    main_code: RomAddress,
    plm_population: RomAddress,
    library_background: RomAddress,
    setup_code: RomAddress,
}

fn state_header(read: Reader<'_>, at: RomAddress) -> Result<StateHeader, Refused> {
    let mut reader = Cursor { at };
    let [
        level_low,
        level_high,
        level_bank,
        tileset,
        music_data,
        music_track,
    ] = reader.take(read)?;
    Ok(StateHeader {
        level_at: crate::rom::address_from_long([level_low, level_high, level_bank]),
        tileset,
        music: Music {
            data: music_data,
            track: music_track,
        },
        fx: reader.pointer(read, FX_BANK)?,
        enemy_population: reader.pointer(read, ENEMY_POPULATION_BANK)?,
        enemy_set: reader.pointer(read, ENEMY_SET_BANK)?,
        layer2_scroll: reader.take(read)?,
        scroll: reader.pointer(read, ROOM_BANK)?,
        special_xray_blocks: reader.pointer(read, ROOM_BANK)?,
        main_code: reader.pointer(read, ROOM_BANK)?,
        plm_population: reader.pointer(read, ROOM_BANK)?,
        library_background: reader.pointer(read, ROOM_BANK)?,
        setup_code: reader.pointer(read, ROOM_BANK)?,
    })
}

fn state(rom: Lorom<'_>, at: RomAddress, size: Screens) -> Result<RoomState, Refused> {
    let header = state_header(Reader::new(rom, "state header"), at)?;
    let DecodedPopulation { plms, scroll_lists } = population(rom, header.plm_population)?;
    let DecodedLevel {
        data: level,
        layers,
    } = level(rom, header.level_at)?;
    let scroll_areas = scroll_areas(rom, header.scroll, size)?;
    Ok(RoomState {
        at,
        level,
        layers,
        tileset: header.tileset,
        music: header.music,
        fx: header.fx,
        enemy_population: header.enemy_population,
        enemy_set: header.enemy_set,
        layer2_scroll: header.layer2_scroll,
        scroll: header.scroll,
        scroll_areas,
        special_xray_blocks: header.special_xray_blocks,
        main_code: header.main_code,
        plm_population: header.plm_population,
        plms,
        scroll_lists,
        library_background: header.library_background,
        setup_code: header.setup_code,
    })
}

#[cfg(test)]
mod tests;
