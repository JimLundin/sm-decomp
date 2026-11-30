//! Decode room headers, conditions, states and door lists.

pub use crate::address_map::{AddressMap, Location, StatePart};
use crate::level::{Level, decode as decode_level, scroll_areas};
use crate::plm::{ScrollLists, population};
use crate::reader::{Reader, Refused, Why};
use crate::rom::{Lorom, RomAddress};
use data::id::RoomId;
use data::level::{BlockKind, DoorIndex, ScrollArea};
use data::plm::PlmPopulation;
use data::room::{
    Area, BossKind, Event, MapPosition, ROOM_BANK, RoomKey, Screens, Scrollers, Set, event,
};

/// Door headers.
const DOOR_BANK: u8 = 0x83;
/// Where a bank's ROM starts: a 16-bit pointer below it names work RAM or a register, not a
/// record of the ROM.
const BANK_ROM: u16 = 0x8000;
/// FX lists.
const FX_BANK: u8 = 0x83;
/// Enemy populations.
const ENEMY_POPULATION_BANK: u8 = 0xa1;
/// Enemy graphics sets.
const ENEMY_SET_BANK: u8 = 0xb4;

/// The dense IDs of the loaded rooms: each room's ID is its place in the load list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomMap {
    keys: Vec<RoomKey>,
}

impl RoomMap {
    /// The map of `keys`, in order, or `None` if a key repeats or there are too many.
    #[must_use]
    pub fn new(keys: Vec<RoomKey>) -> Option<Self> {
        let distinct = keys
            .iter()
            .enumerate()
            .all(|(index, key)| !keys.iter().take(index).any(|earlier| earlier == key));
        (distinct && u16::try_from(keys.len()).is_ok()).then_some(Self { keys })
    }

    /// The ID of the room with `key`.
    #[must_use]
    pub fn id(&self, key: RoomKey) -> Option<RoomId> {
        self.keys
            .iter()
            .position(|&known| known == key)
            .and_then(|index| u16::try_from(index).ok())
            .map(RoomId)
    }

    /// The key of the room with `id`.
    #[must_use]
    pub fn key(&self, id: RoomId) -> Option<RoomKey> {
        self.keys.get(usize::from(id.0)).copied()
    }

    /// Each room's key and ID, in ID order.
    pub fn iter(&self) -> impl Iterator<Item = (RoomKey, RoomId)> + '_ {
        self.keys
            .iter()
            .zip(0..)
            .map(|(&key, id)| (key, RoomId(id)))
    }
}

/// A set of the current area's boss bits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct BossBits(pub u8);

/// The boss kind each boss bit names.
const BOSS_KINDS: [(u8, BossKind); 3] = [
    (1, BossKind::MainBoss),
    (2, BossKind::MiniBoss),
    (4, BossKind::Torizo),
];

impl BossBits {
    /// The area's main boss alone, which the main-boss condition asks about.
    pub const MAIN_BOSS: Self = Self(1);

    /// The boss kinds these bits name, or none when one names no kind.
    #[must_use]
    pub fn kinds(self) -> Option<Set<BossKind>> {
        let known = BOSS_KINDS.iter().fold(0, |all, &(bit, _)| all | bit);
        (self.0 & !known == 0).then(|| {
            let mut kinds = Set::default();
            for &(bit, kind) in &BOSS_KINDS {
                kinds[kind] = self.0 & bit != 0;
            }
            kinds
        })
    }
}

/// A state condition other than the default.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Condition {
    /// The room was entered through this door.
    Door(RomAddress),
    /// The area's main boss is dead.
    MainAreaBossDead,
    /// The event is set.
    Event(Event),
    /// One of these boss bits is set for the area.
    BossDead(BossBits),
    /// The Morph Ball is collected.
    MorphBall,
    /// The Morph Ball and missiles are collected.
    MorphBallAndMissiles,
    /// Power bombs are collected.
    PowerBombs,
    /// The Speed Booster is collected.
    SpeedBooster,
}

/// A state's place in its room's list, the default last.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StateIndex(pub u8);

/// The music a state plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Music {
    /// The music data set.
    pub data: u8,
    /// The track in it.
    pub track: u8,
}

/// The decompressed level data: the layer 1 size word, then layer 1, BTS and layer 2.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LevelData {
    /// Where the compressed stream is.
    pub at: RomAddress,
    /// The decompressed bytes.
    pub bytes: Vec<u8>,
}

impl LevelData {
    /// The leading word: layer 1's size in bytes.
    #[must_use]
    pub const fn layer1_bytes(&self) -> Option<u16> {
        let [low, high, ..] = self.bytes.as_slice() else {
            return None;
        };
        Some(u16::from_le_bytes([*low, *high]))
    }
}

/// A state header's records.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomState {
    /// Where the state header is.
    pub at: RomAddress,
    /// The level data, decompressed at load.
    pub level: LevelData,
    /// The level data's blocks.
    pub layers: Level,
    /// The tileset's index.
    pub tileset: u8,
    /// The music.
    pub music: Music,
    /// The FX list.
    pub fx: RomAddress,
    /// The enemy population.
    pub enemy_population: RomAddress,
    /// The enemy graphics set.
    pub enemy_set: RomAddress,
    /// Layer 2's scroll rates, as the original stores them (`x`, `y`).
    pub layer2_scroll: [u8; 2],
    /// The scroll table.
    pub scroll: RomAddress,
    /// The scroll areas it gives, a screen each, row-major; a table's go on past the room's
    /// screens with the run after them (`scroll_areas`).
    pub scroll_areas: Vec<ScrollArea>,
    /// The special x-ray blocks.
    pub special_xray_blocks: RomAddress,
    /// The room's main code.
    pub main_code: RomAddress,
    /// The PLM population.
    pub plm_population: RomAddress,
    /// The PLMs it places.
    pub plms: PlmPopulation,
    /// Where the scroll change lists its scroll PLMs name are.
    pub scroll_lists: ScrollLists,
    /// The library background.
    pub library_background: RomAddress,
    /// The room's setup code.
    pub setup_code: RomAddress,
}

/// A state chosen by a condition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConditionalState {
    /// The condition.
    pub condition: Condition,
    /// The state it chooses.
    pub state: RoomState,
}

/// Where a door of a room's door list leads, as its door header's destination says.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Door {
    /// To the room whose header the destination names: a door block of this door lets her
    /// through, and her passage to that room starts.
    ToRoom(RoomKey),
    /// Nowhere: an elevator's doorway, whose door block is solid to her.
    Nowhere,
    /// A door whose header pointer names work RAM, not a header (the unused room's list holds
    /// one): the original reads the destination from whatever the RAM holds there.
    HeaderInRam(u16),
}

impl Door {
    /// The door whose header names `destination`: a pointer below the room bank's ROM names no
    /// room.
    #[must_use]
    pub const fn leading_to(destination: u16) -> Self {
        if destination >= BANK_ROM {
            Self::ToRoom(RoomKey::from_room_pointer(destination))
        } else {
            Self::Nowhere
        }
    }
}

/// A room's door list: where it is, and its doors by their place in it.
///
/// The list holds no count of its own: the room's door blocks name their places in it. So it
/// holds a door for each place up to the last a door block of any of the room's states names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DoorList {
    /// Where the list is: a word a door, each its door header's place in the door bank.
    pub at: RomAddress,
    /// The doors, by their place (`DoorIndex::place`).
    pub doors: Vec<Door>,
}

/// A room header and its states.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Room {
    /// The room's stable key.
    pub key: RoomKey,
    /// The room's index in its area.
    pub index: u8,
    /// The area.
    pub area: Area,
    /// The top-left corner on the area map.
    pub map_position: MapPosition,
    /// The size.
    pub size: Screens,
    /// The vertical scrollers.
    pub scrollers: Scrollers,
    /// The CRE bits, as the original stores them.
    pub cre: u8,
    /// The door list.
    pub doors: DoorList,
    /// The conditional states, in the order they're checked.
    pub conditional: Vec<ConditionalState>,
    /// The default state.
    pub default: RoomState,
}

impl Room {
    /// The state at `index`.
    #[must_use]
    pub fn state(&self, index: StateIndex) -> Option<&RoomState> {
        let index = usize::from(index.0);
        self.conditional
            .get(index)
            .map(|entry| &entry.state)
            .or_else(|| (index == self.conditional.len()).then_some(&self.default))
    }

    /// Each state with its index, the default last.
    pub fn states(&self) -> impl Iterator<Item = (StateIndex, &RoomState)> + '_ {
        self.conditional
            .iter()
            .map(|entry| &entry.state)
            .chain(core::iter::once(&self.default))
            .zip(0..)
            .map(|(state, index)| (StateIndex(index), state))
    }
}

/// The loaded rooms, by ID.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rooms {
    map: RoomMap,
    rooms: Vec<Room>,
}

impl Rooms {
    /// Decode the rooms in `keys`, in order, and the address map of what they read.
    ///
    /// # Errors
    ///
    /// [`Refused`] if a key repeats or a room doesn't decode.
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
            .collect::<Result<_, Refused>>()?;
        Ok((Self { map, rooms }, addresses))
    }

    /// The map from keys to IDs.
    #[must_use]
    pub const fn map(&self) -> &RoomMap {
        &self.map
    }

    /// The room with `id`.
    #[must_use]
    pub fn get(&self, id: RoomId) -> Option<&Room> {
        self.rooms.get(usize::from(id.0))
    }
}

/// Add `room`'s locations to `addresses`.
fn record(addresses: &mut AddressMap, id: RoomId, room: &Room) {
    addresses.insert(Location::RoomHeader(id), room.key.0);
    addresses.insert(Location::DoorList(id), room.doors.at);
    for (index, state) in room.states() {
        for (part, address) in [
            (StatePart::Header, state.at),
            (StatePart::LevelData, state.level.at),
            (StatePart::Fx, state.fx),
            (StatePart::EnemyPopulation, state.enemy_population),
            (StatePart::EnemySet, state.enemy_set),
            (StatePart::Scroll, state.scroll),
            (StatePart::PlmPopulation, state.plm_population),
            (StatePart::LibraryBackground, state.library_background),
        ] {
            addresses.insert(Location::State(id, index, part), address);
        }
    }
}

/// A cursor over records in one bank.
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

    /// A 16-bit pointer into `bank`.
    fn pointer(&mut self, bank: u8) -> Result<RomAddress, Refused> {
        Ok(RomAddress::new(bank, self.next_word()?))
    }
}

/// Decode the room whose header is at `key`.
///
/// # Errors
///
/// [`Refused`] if a record is outside the image, names an unknown area or condition, or
/// its level data doesn't decompress.
pub fn decode(rom: Lorom<'_>, key: RoomKey) -> Result<Room, Refused> {
    read_room(rom, key).map_err(|error| error.in_record(&format!("room {key:?}")))
}

fn read_room(rom: Lorom<'_>, key: RoomKey) -> Result<Room, Refused> {
    let read = Reader::new(rom, "header");
    let mut reader = Cursor { read, at: key.0 };
    let [index, area, x, y, width, height, up, down, cre] = reader.take()?;
    let size = Screens { width, height };
    let area = Area::try_from(area).map_err(|_| read.refused(Why::Unknown))?;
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
    let doors = door_list(rom, doors, states)?;
    Ok(Room {
        key,
        index,
        area,
        map_position: MapPosition { x, y },
        size,
        scrollers: Scrollers { up, down },
        cre,
        doors,
        conditional,
        default,
    })
}

/// The door list at `at`, as far as the door blocks of `states` name its places.
fn door_list<'a>(
    rom: Lorom<'_>,
    at: RomAddress,
    states: impl Iterator<Item = &'a RoomState>,
) -> Result<DoorList, Refused> {
    let named = states
        .flat_map(|state| &state.layers.layer1)
        .filter_map(|block| {
            if let BlockKind::Door(index) = block.kind {
                Some(index)
            } else {
                None
            }
        })
        .map(DoorIndex::place)
        .max();
    let count = named.map_or(0, |last| last.saturating_add(1));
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
        .collect::<Result<_, Refused>>()?;
    Ok(DoorList { at, doors })
}

/// The level data at `at`, decompressed and decoded.
fn level(rom: Lorom<'_>, at: RomAddress) -> Result<(LevelData, Level), Refused> {
    let read = Reader::new(rom, "level data");
    let level = LevelData {
        at,
        bytes: read.decompressed(at)?,
    };
    let layers = decode_level(&level.bytes)?;
    Ok((level, layers))
}

/// The next state condition, or `None` at the default condition that ends the list.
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

/// The state header at `at` of a room of `size`, its level data decompressed and decoded.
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
    let (plms, scroll_lists) = population(rom, plm_population)?;
    let (level, layers) = level(rom, level_at)?;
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

// ROM sources for the data above, kept out of the public docs (the original's bank and
// RAM addresses, as the decoders use them):
// Room headers and their states, decoded from bank `$8F` (D15).
// conditions in order and loads the first state whose condition holds (`$8F:E5E6` to
// `$8F:E678` are the condition routines).
// The Morph Ball Room, `$8F:9E9F`.
// The original's 16-bit room pointer for this room, if its header is in bank `$8F`.
// `$E5EB` (unused): the room was entered through this door.
// `$E5FF`: the area's main boss is dead.
// `$E612`: the event is set.
// `$E629`: one of these boss bits is set for the area.
// `$E640` (unused): the Morph Ball is collected.
// `$E652`: the Morph Ball and missiles are collected.
// `$E669`: power bombs are collected.
// `$E678` (unused): the Speed Booster is collected.
// Where a door leads: the door block's reactions (bank `$94` log, `$94:938B` horizontal and
// `$94:93CE` vertical) read the word at `$8F:[$07B5] + (BTS & 7Fh) * 2`, the door header's
// pointer, then the header's first word, its destination room header. One of 8000h or more
// sets the door pointer (`$078D`) and game state 9 and returns carry clear: the move goes on.
// Any other is an elevator's doorway (`$94:93BD`): solid, and in a pose below 9 she stands on
// the elevator (`$0E16`).
// The unused room whose door list names a header in work RAM is `$8F:B3E1`.
