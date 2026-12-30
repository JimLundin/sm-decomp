use super::{
    Area, Condition, Cursor, Door, Event, LoadedRooms, Location, Lorom, MapPosition, Music,
    ROOM_BANK, Reader, Refused, RomAddress, Room, RoomId, RoomKey, RoomMap, RoomState, Rooms,
    Screens, ScrollArea, Scrollers, StateIndex, StatePart, Why, condition, decode,
};
use crate::rom::{TestPatch, blank_image};
use std::collections::{BTreeMap, BTreeSet};
use types::room_cell::RoomMarkFlag;

fn room_bank(offset: u16) -> usize {
    usize::from(offset & 0x7fff) | 0x78000
}

fn state_bytes(level: u16, tileset: u8) -> Vec<u8> {
    let [low, high] = level.to_le_bytes();
    [low, high, 0x8f, tileset, 0x06, 0x07]
        .into_iter()
        .chain(
            [0x8290_u16, 0x93ac, 0x8b9e]
                .into_iter()
                .flat_map(u16::to_le_bytes),
        )
        .chain([0xc1, 0xc1])
        .chain(
            [0x9eed_u16, 0x0000, 0x0000, 0x867e, 0xbaf4, 0x91d5]
                .into_iter()
                .flat_map(u16::to_le_bytes),
        )
        .collect()
}

fn put(offset: u16, bytes: &[u8]) -> TestPatch {
    TestPatch::bytes(room_bank(offset), bytes)
}

fn synthetic_with(changes: Vec<TestPatch>) -> Vec<u8> {
    let header = [
        0x13, 0x01, 0x2b, 0x02, 0x08, 0x03, 0x70, 0xa0, 0x00, 0x91, 0x9e,
    ];
    let patches: Vec<TestPatch> = [
        put(0x8000, &header),
        put(0x800b, &[0x12, 0xe6, 0x00, 0x00, 0x81, 0xe6, 0xe5]),
        put(0x8012, &state_bytes(0x9000, 6)),
        put(0x8100, &state_bytes(0x9010, 7)),
        put(0x9000, &[0x01, 0x04, 0x00, 0x25, 0x0a, 0xff]),
        put(0x9010, &[0x04, 0x02, 0x00, 0x11, 0x22, 0x33, 0xff]),
    ]
    .into_iter()
    .chain(changes)
    .collect();
    blank_image(0x80000, &patches)
}

fn synthetic() -> Vec<u8> {
    synthetic_with(Vec::new())
}

const SYNTHETIC: RoomKey = RoomKey::from_room_pointer(0x8000);

#[test]
fn a_header_and_its_states_decode() {
    let image = synthetic();
    let room = decode(Lorom::new(&image), SYNTHETIC).unwrap();
    assert_eq!(room.index, 0x13);
    assert_eq!(room.area, Area::Brinstar);
    assert_eq!(room.map_position, MapPosition { x: 0x2b, y: 0x02 });
    assert_eq!(
        room.size,
        Screens {
            width: 8,
            height: 3
        }
    );
    assert_eq!(
        room.scrollers,
        Scrollers {
            up: 0x70,
            down: 0xa0
        }
    );
    assert_eq!(room.doors.at, RomAddress::new(0x8f, 0x9e91));
    assert_eq!(room.doors.doors, []);
    assert_eq!(room.conditional.len(), 1);
    check_synthetic_conditional(&room);
    check_synthetic_default(&room.default);
}

fn check_synthetic_conditional(room: &Room) {
    let conditional = room.conditional.first().unwrap();
    assert_eq!(conditional.condition, Condition::Event(Event::PlanetAwake));
    assert_eq!(conditional.state.at, RomAddress::new(0x8f, 0x8100));
    assert_eq!(conditional.state.tileset, 7);
    assert_eq!(
        conditional.state.level.bytes,
        [0x02, 0x00, 0x11, 0x22, 0x33]
    );
    let spike_air = data::level::Block {
        kind: data::level::BlockKind::SpikeAir(data::level::Bts(0x33)),
        tile: data::level::Tile::from_word(0x0211),
    };
    assert_eq!(conditional.state.layers.layer1, [spike_air]);
}

fn check_synthetic_default(default: &RoomState) {
    assert_eq!(default.at, RomAddress::new(0x8f, 0x8012));
    assert_eq!(default.tileset, 6);
    assert_eq!(default.music, Music { data: 6, track: 7 });
    assert_eq!(default.fx, RomAddress::new(0x83, 0x8290));
    assert_eq!(default.enemy_population, RomAddress::new(0xa1, 0x93ac));
    assert_eq!(default.enemy_set, RomAddress::new(0xb4, 0x8b9e));
    assert_eq!(default.layer2_scroll, [0xc1, 0xc1]);
    assert_eq!(default.scroll, RomAddress::new(0x8f, 0x9eed));
    assert_eq!(default.plm_population, RomAddress::new(0x8f, 0x867e));
    assert_eq!(default.library_background, RomAddress::new(0x8f, 0xbaf4));
    assert_eq!(default.setup_code, RomAddress::new(0x8f, 0x91d5));
    assert_eq!(default.level.at, RomAddress::new(0x8f, 0x9000));
    assert_eq!(default.level.layer1_bytes(), Some(4));
    assert_eq!(default.level.bytes.len(), 8);
    let air = data::level::Block::new(0x0a0a, 0x0a);
    assert_eq!(
        air.kind,
        data::level::BlockKind::Air(data::level::Bts(0x0a))
    );
    assert_eq!(
        [air.tile.y_flip, air.tile.x_flip],
        [
            data::level::AxisFlip::Reversed,
            data::level::AxisFlip::Normal
        ]
    );
    assert_eq!(default.layers.layer1, [air, air]);
    assert_eq!(default.layers.layer2, None);
    assert_eq!(
        default.scroll_areas,
        [ScrollArea::Red; data::level::SCROLL_TABLE_BYTES]
    );
}

fn door_bank(offset: u16) -> usize {
    usize::from(offset & 0x7fff) | 0x18000
}

#[test]
fn the_door_list_holds_each_place_a_door_block_names() {
    let image = synthetic_with(Vec::from([
        put(0x9010, &[0x04, 0x02, 0x00, 0x11, 0x92, 0x81, 0xff]),
        put(0x9e91, &[0x00, 0x88, 0x10, 0x88]),
        TestPatch::bytes(door_bank(0x8800), &[0x00, 0x00]),
        TestPatch::bytes(door_bank(0x8810), &[0xf8, 0x91]),
    ]));
    let room = decode(Lorom::new(&image), SYNTHETIC).unwrap();
    assert_eq!(
        room.conditional
            .first()
            .and_then(|entry| entry.state.layers.layer1.first())
            .map(|block| block.kind),
        Some(data::level::BlockKind::Door(types::room_cell::DoorMark {
            door: types::room_cell::DoorPlace(1),
            flag: RoomMarkFlag::Set,
        }))
    );
    assert_eq!(
        room.doors.doors,
        [
            Door::Nowhere,
            Door::ToRoom(RoomKey::from_room_pointer(0x91f8))
        ]
    );
}

#[test]
fn a_state_index_counts_the_conditional_states_then_the_default() {
    let image = synthetic();
    let room = decode(Lorom::new(&image), SYNTHETIC).unwrap();
    assert_eq!(
        room.state(StateIndex(0)),
        room.conditional.first().map(|entry| &entry.state)
    );
    assert_eq!(room.state(StateIndex(1)), Some(&room.default));
    assert_eq!(room.state(StateIndex(2)), None);
}

#[test]
fn states_include_the_default_at_the_last_representable_index() {
    let image = synthetic();
    let mut room = decode(Lorom::new(&image), SYNTHETIC).unwrap();
    let conditional = room.conditional.first().unwrap().clone();
    room.conditional.resize(usize::from(u8::MAX), conditional);
    assert_eq!(room.states().last(), Some(&&room.default));
    assert_eq!(room.state(StateIndex(u8::MAX)), Some(&room.default));
}

#[test]
fn unknown_areas_conditions_and_events_are_errors() {
    let image = synthetic_with(Vec::from([put(0x8001, &[9])]));
    assert_eq!(
        decode(Lorom::new(&image), SYNTHETIC),
        Err(Refused::new("header", Why::Unknown).in_record(&format!("room {SYNTHETIC:?}")))
    );
    let changed_image = synthetic_with(Vec::from([put(0x800b, &[0x34, 0x12])]));
    assert_eq!(
        decode(Lorom::new(&changed_image), SYNTHETIC),
        Err(Refused::new("state condition", Why::Unknown).in_record(&format!("room {SYNTHETIC:?}")))
    );
    let alternate_image = synthetic_with(Vec::from([put(0x800d, &[0x16])]));
    assert_eq!(
        decode(Lorom::new(&alternate_image), SYNTHETIC),
        Err(Refused::new("state condition", Why::Unknown).in_record(&format!("room {SYNTHETIC:?}")))
    );
}

#[test]
fn the_room_map_gives_dense_ids_in_load_order() {
    let other = RoomKey::from_room_pointer(0x91f8);
    let map = RoomMap::new(Vec::from([RoomKey::MORPH_BALL_ROOM, other])).unwrap();
    assert_eq!(map.id(RoomKey::MORPH_BALL_ROOM), Some(RoomId(0)));
    assert_eq!(map.id(other), Some(RoomId(1)));
    assert_eq!(map.key(RoomId(1)), Some(other));
    assert_eq!(map.id(RoomKey::from_room_pointer(0x92fd)), None);
    assert_eq!(RoomMap::new(Vec::from([other, other])), None);
    assert_eq!(RoomKey::MORPH_BALL_ROOM.room_pointer(), Some(0x9e9f));
}

#[test]
fn loading_records_each_location() {
    let image = synthetic();
    let LoadedRooms { rooms, addresses } = Rooms::load(Lorom::new(&image), &[SYNTHETIC]).unwrap();
    let id = rooms.map().id(SYNTHETIC).unwrap();
    assert_eq!(rooms.get(id).map(|room| room.key), Some(SYNTHETIC));
    assert_eq!(addresses.get(Location::RoomHeader(id)), Some(SYNTHETIC.0));
    assert_eq!(
        addresses.get(Location::State(id, StateIndex(1), StatePart::LevelData)),
        Some(RomAddress::new(0x8f, 0x9000))
    );
    assert_eq!(
        addresses.get(Location::State(id, StateIndex(0), StatePart::Header)),
        Some(RomAddress::new(0x8f, 0x8100))
    );
}

#[test]
#[ignore = "requires the player's ROM"]
fn the_morph_ball_room_decodes_as_the_bank_log_says() {
    let cartridge = crate::rom::required_rom();
    let LoadedRooms {
        rooms: loaded,
        addresses,
    } = Rooms::load(cartridge.lorom(), &[RoomKey::MORPH_BALL_ROOM]).unwrap();
    let id = loaded.map().id(RoomKey::MORPH_BALL_ROOM).unwrap();
    let room = loaded.get(id).unwrap();
    assert_eq!(room.area, Area::Brinstar);
    assert_eq!(
        room.size,
        Screens {
            width: 8,
            height: 3
        }
    );
    assert_eq!(room.conditional.len(), 1);
    let conditional = room.conditional.first().unwrap();
    assert_eq!(conditional.condition, Condition::Event(Event::PlanetAwake));
    assert_eq!(conditional.state.at, RomAddress::new(0x8f, 0x9ecb));

    let index = StateIndex(1);
    let state = room.state(index).unwrap();
    check_morph_header(state);
    check_morph_layout(room, state);
    check_morph_doors(room, state);

    assert_eq!(
        addresses.get(Location::State(id, index, StatePart::PlmPopulation)),
        Some(RomAddress::new(0x8f, 0x867e))
    );
}

fn check_morph_header(state: &RoomState) {
    assert_eq!(state.at, RomAddress::new(0x8f, 0x9eb1));
    assert_eq!(state.level.at, RomAddress::new(0xc5, 0xded5));
    assert_eq!(state.tileset, 6);
    assert_eq!(state.music, Music { data: 6, track: 7 });
    assert_eq!(state.fx, RomAddress::new(0x83, 0x8290));
    assert_eq!(state.enemy_population, RomAddress::new(0xa1, 0x93ac));
    assert_eq!(state.layer2_scroll, [0xc1, 0xc1]);
    assert_eq!(state.scroll, RomAddress::new(0x8f, 0x9eed));
    assert_eq!(state.plm_population, RomAddress::new(0x8f, 0x867e));
    assert_eq!(state.library_background, RomAddress::new(0x8f, 0xbaf4));
    assert_eq!(state.setup_code, RomAddress::new(0x8f, 0x91d5));
}

#[derive(Debug, PartialEq, Eq)]
enum DoorLead {
    Room,
    Elsewhere,
}

const fn door_lead(door: Door) -> DoorLead {
    match door {
        Door::ToRoom(_) => DoorLead::Room,
        Door::Nowhere | Door::HeaderInRam(_) => DoorLead::Elsewhere,
    }
}

fn check_morph_doors(room: &Room, state: &RoomState) {
    assert_eq!(
        Vec::from_iter(room.doors.doors.iter().copied().map(door_lead)),
        [
            DoorLead::Room,
            DoorLead::Room,
            DoorLead::Room,
            DoorLead::Elsewhere
        ]
    );
    let areas: Vec<ScrollArea> = std::iter::repeat_n(ScrollArea::Red, 5)
        .chain([ScrollArea::Green])
        .chain(std::iter::repeat_n(ScrollArea::Red, 10))
        .chain(std::iter::repeat_n(ScrollArea::Blue, 8))
        .collect();
    assert!(
        state.scroll_areas.get(..24) == Some(areas.as_slice()),
        "the morph ball room's first scroll areas differ"
    );
}

fn check_morph_layout(room: &Room, state: &RoomState) {
    let layer1 = room.size.blocks().wrapping_mul(2);
    assert_eq!(state.level.layer1_bytes().map(usize::from), Some(layer1));
    let bts = room.size.blocks();
    assert_eq!(
        state.level.bytes.len(),
        layer1.wrapping_add(bts).wrapping_add(2)
    );

    let blocks = &state.layers.layer1;
    assert_eq!(blocks.len(), room.size.blocks());
    assert_eq!(state.layers.layer2.as_ref().map(Vec::len), None);
    let (words, attributes) = state
        .level
        .bytes
        .get(2..)
        .unwrap()
        .split_at_checked(layer1)
        .unwrap();
    let (pairs, _) = words.as_chunks::<2>();
    assert!(
        blocks
            .iter()
            .map(|block| block.word().to_le_bytes())
            .collect::<Vec<_>>()
            == pairs,
        "a block differs from its cartridge word"
    );
    assert!(
        blocks
            .iter()
            .map(|block| block.kind.cartridge_bts())
            .collect::<Vec<_>>()
            == attributes.iter().copied().map(Some).collect::<Vec<_>>(),
        "a block differs from its cartridge attribute"
    );
    assert_eq!(state.scroll_areas.len(), data::level::SCROLL_TABLE_BYTES);
    let kinds: BTreeSet<u8> = blocks.iter().map(|block| block.kind.nybble()).collect();
    assert_eq!(kinds, BTreeSet::from([0x0, 0x1, 0x8, 0x9, 0xc, 0xd, 0xf]));
}

fn source_word(rom: Lorom<'_>, address: RomAddress) -> u16 {
    let bytes = rom.read(address, 2).unwrap();
    u16::from_le_bytes(bytes.try_into().unwrap())
}

struct HeaderConditions {
    doors: RomAddress,
    conditions: Vec<Condition>,
}

fn conditions(image: Lorom<'_>, pointer: u16) -> Result<HeaderConditions, Refused> {
    let read = Reader::new(image, "test room header");
    let mut reader = Cursor {
        at: RomAddress::new(ROOM_BANK, pointer),
    };
    let _: [u8; 9] = reader.take(read)?;
    let doors = reader.pointer(read, ROOM_BANK)?;
    let conditions = std::iter::repeat(())
        .map(|()| next_condition(&mut reader, read))
        .map_while(Result::transpose)
        .collect::<Result<Vec<Condition>, Refused>>()?;
    Ok(HeaderConditions { doors, conditions })
}

fn next_condition(reader: &mut Cursor, read: Reader<'_>) -> Result<Option<Condition>, Refused> {
    match condition(reader, read)? {
        Some(found) => {
            let _state = reader.pointer(read, ROOM_BANK)?;
            Ok(Some(found))
        }
        None => Ok(None),
    }
}

fn every_room(image: Lorom<'_>) -> BTreeMap<u16, Vec<Condition>> {
    let headers = 0x91f8..0xe900;
    let empty = BTreeMap::new();
    (0..8_u16)
        .rev()
        .map(|area| area_list(image, area))
        .map(|list| source_word(image, RomAddress::new(0x80, list)))
        .fold(empty, |rooms, at| visited(image, rooms, at, &headers))
}

fn area_list(image: Lorom<'_>, area: u16) -> u16 {
    source_word(
        image,
        RomAddress::new(0x80, 0xc4b5_u16.wrapping_add(area.wrapping_mul(2))),
    )
}

fn visited(
    image: Lorom<'_>,
    rooms: BTreeMap<u16, Vec<Condition>>,
    pointer: u16,
    headers: &std::ops::Range<u16>,
) -> BTreeMap<u16, Vec<Condition>> {
    if rooms.contains_key(&pointer) {
        rooms
    } else {
        explored(image, rooms, pointer, headers)
    }
}

fn explored(
    image: Lorom<'_>,
    mut rooms: BTreeMap<u16, Vec<Condition>>,
    pointer: u16,
    headers: &std::ops::Range<u16>,
) -> BTreeMap<u16, Vec<Condition>> {
    let header = conditions(image, pointer);
    assert_eq!(header.as_ref().err(), None, "room {pointer:#06X}");
    let HeaderConditions {
        doors: list,
        conditions: read,
    } = header.unwrap();
    let _ = rooms.insert(pointer, read);
    room_targets(image, list, headers)
        .into_iter()
        .rev()
        .fold(rooms, |found, next| visited(image, found, next, headers))
}

fn room_targets(
    image: Lorom<'_>,
    list: RomAddress,
    room_headers: &std::ops::Range<u16>,
) -> Vec<u16> {
    (0..=u16::MAX)
        .map(|door| list.offset.wrapping_add(door.wrapping_mul(2)))
        .map(|at| source_word(image, RomAddress::new(list.bank, at)))
        .take_while(|&entry| entry >= 0x8000)
        .map(|entry| source_word(image, RomAddress::new(0x83, entry)))
        .take_while(|&next| next == 0 || room_headers.contains(&next))
        .filter(|&next| next != 0)
        .collect()
}

#[test]
#[ignore = "requires the player's ROM"]
fn every_rooms_conditions_name_only_known_events() {
    let cartridge = crate::rom::required_rom();
    let rooms = every_room(cartridge.lorom());
    assert_eq!(rooms.len(), 262);
    let events: BTreeSet<Event> = rooms
        .values()
        .flatten()
        .filter_map(|&condition| match condition {
            Condition::Event(event) => Some(event),
            Condition::Door(_)
            | Condition::AreaBossDead
            | Condition::BossDead(_)
            | Condition::MorphBall
            | Condition::MorphWithMissiles
            | Condition::PowerBombs
            | Condition::SpeedBooster => None,
        })
        .collect();
    assert_eq!(
        events,
        BTreeSet::from([
            Event::PlanetAwake,
            Event::MotherBrainTankBroken,
            Event::GlassTunnelBroken,
            Event::ShaktoolPath,
            Event::TimeBombSet,
            Event::MetroidRoom1Empty,
            Event::MetroidRoom2Empty,
            Event::MetroidRoom3Empty,
            Event::MetroidRoom4Empty,
            Event::TourianRoomsUnset,
        ])
    );
}

#[test]
fn room_ordinals_preserve_bank_and_input_order() {
    let first = RoomKey(RomAddress::new(1, 21));
    let second = RoomKey(RomAddress::new(2, 21));
    let reversed = RoomMap::new(Vec::from([second, first])).unwrap();

    assert_eq!(reversed.id(second), Some(RoomId(0)));
    assert_eq!(reversed.id(first), Some(RoomId(1)));
    assert_eq!(reversed.key(RoomId(0)), Some(second));
    assert_eq!(reversed.key(RoomId(1)), Some(first));
    assert_eq!(reversed.key(RoomId(2)), None);
    assert_eq!(RoomMap::new(Vec::from([second, first, second])), None);
    assert_eq!(RoomMap::new(Vec::new()).unwrap().iter().next(), None);
}

#[test]
fn room_ordinal_capacity_excludes_maximum_id() {
    let capacity = u16::MAX;
    let last = capacity.saturating_sub(1);
    let keys = (0..capacity)
        .rev()
        .map(|offset| RoomKey(RomAddress::new(1, offset)));
    let largest = RoomMap::new(keys.clone().collect()).unwrap();
    assert_eq!(
        largest.key(RoomId(0)),
        Some(RoomKey(RomAddress::new(1, last)))
    );
    assert_eq!(
        largest.key(RoomId(last)),
        Some(RoomKey(RomAddress::new(1, 0)))
    );
    assert_eq!(largest.key(RoomId(capacity)), None);

    let oversized = keys.chain([RoomKey(RomAddress::new(1, capacity))]);
    assert_eq!(RoomMap::new(oversized.collect()), None);
}
