//! The importer: the world's rooms from the ROM, the only code that knows where the original
//! keeps each registered room.
//!
//! It decodes each room's header, its states and its door list (`crate::room`) and writes the
//! records of `data::assets::world`, each room under the id the registry gives it. Where the
//! original names other content by its place (a door's doorway and destination, the doorway a
//! condition asks about, a version's tileset), the importer names it by our id, and refuses a
//! place no id stands for.
//!
//! It is also the only code that knows where the original keeps what it imported: the
//! verifier asks it ([`key`], [`version_places`], [`tileset_index`]) to read the work RAM's
//! pointers (K1).

use std::collections::BTreeMap;

use crate::plm::ScrollLists;
use crate::reader::{Reader, Refused, Why};
use crate::rom::{Lorom, RomAddress};
use crate::room::{self, BossBits, RoomState};
use crate::tileset::TilesetIndex;
use data::assets::tilesets::{
    BRINSTAR, CERES, CERES_ELEVATOR, CERES_ELEVATOR_ESCAPE, CERES_ESCAPE, CERES_RIDLEY,
    CERES_RIDLEY_ESCAPE,
};
use data::assets::world::doorways::{
    DEAD_SCIENTIST_TO_ESCAPE_58, DEAD_SCIENTIST_TO_MAGNET_STAIRS, ELEVATOR_TO_FALLING_TILE,
    ESCAPE_58_TO_DEAD_SCIENTIST, ESCAPE_58_TO_RIDLEY, FALLING_TILE_TO_ELEVATOR,
    FALLING_TILE_TO_MAGNET_STAIRS, MAGNET_STAIRS_TO_DEAD_SCIENTIST, MAGNET_STAIRS_TO_FALLING_TILE,
    MORPH_BALL_TO_CONSTRUCTION, MORPH_BALL_TO_ELEVATOR, MORPH_BALL_TO_GREEN_HILL,
    RIDLEY_TO_ESCAPE_58,
};
use data::assets::world::rooms::{
    BLUE_BRINSTAR_ELEVATOR_ROOM, CERES_ELEVATOR_ROOM, CERES_RIDLEY_ROOM, CONSTRUCTION_ZONE,
    DEAD_SCIENTIST_ROOM, ESCAPE_ROOM_58, FALLING_TILE_ROOM, GREEN_HILL_ZONE, MAGNET_STAIRS_ROOM,
    MORPH_BALL_ROOM,
};
use data::assets::world::{
    self, Arrival, Back, Conditional, DoorRule, Doorway, Heading, Item, MapPlace, Pair, Room,
    RoomSetup, ScreenCoordinate, Version, World,
};
use data::id::{DoorwayId, RoomId, TilesetId};
use data::room::{RoomKey, Screens};

/// The original's place for each registered room: its header's pointer in the room bank.
const PLACES: [(RoomId, u16); 10] = [
    (MORPH_BALL_ROOM, 0x9e9f),
    (CERES_ELEVATOR_ROOM, 0xdf45),
    (FALLING_TILE_ROOM, 0xdf8d),
    (MAGNET_STAIRS_ROOM, 0xdfd7),
    (DEAD_SCIENTIST_ROOM, 0xe021),
    (ESCAPE_ROOM_58, 0xe06b),
    (CERES_RIDLEY_ROOM, 0xe0b5),
    (GREEN_HILL_ZONE, 0x9e52),
    (CONSTRUCTION_ZONE, 0x9f11),
    (BLUE_BRINSTAR_ELEVATOR_ROOM, 0x97b5),
];

/// The bank of the door headers.
const DOOR_BANK: u8 = 0x83;

/// The bank of the room headers and of the code their states and doors name.
const ROOM_BANK: u8 = 0x8f;

/// The original's place for each registered doorway: its door header's pointer in the door
/// bank, which a door list and a doorway's condition name.
const DOORWAYS: [(DoorwayId, u16); 13] = [
    (MORPH_BALL_TO_GREEN_HILL, 0x8e9e),
    (MORPH_BALL_TO_CONSTRUCTION, 0x8eaa),
    (MORPH_BALL_TO_ELEVATOR, 0x8eb6),
    (ELEVATOR_TO_FALLING_TILE, 0xab4c),
    (FALLING_TILE_TO_ELEVATOR, 0xab58),
    (FALLING_TILE_TO_MAGNET_STAIRS, 0xab64),
    (MAGNET_STAIRS_TO_FALLING_TILE, 0xab70),
    (MAGNET_STAIRS_TO_DEAD_SCIENTIST, 0xab7c),
    (DEAD_SCIENTIST_TO_MAGNET_STAIRS, 0xab88),
    (DEAD_SCIENTIST_TO_ESCAPE_58, 0xab94),
    (ESCAPE_58_TO_DEAD_SCIENTIST, 0xaba0),
    (ESCAPE_58_TO_RIDLEY, 0xabac),
    (RIDLEY_TO_ESCAPE_58, 0xabb8),
];

/// The original's place for each registered tileset: its index in the tileset table, the byte
/// a room state names it by.
const TILESETS: [(TilesetId, TilesetIndex); 7] = [
    (BRINSTAR, TilesetIndex(6)),
    (CERES, TilesetIndex(15)),
    (CERES_ESCAPE, TilesetIndex(16)),
    (CERES_ELEVATOR, TilesetIndex(17)),
    (CERES_ELEVATOR_ESCAPE, TilesetIndex(18)),
    (CERES_RIDLEY, TilesetIndex(19)),
    (CERES_RIDLEY_ESCAPE, TilesetIndex(20)),
];

/// The rooms the engine loads: slice 0's Morph Ball Room and Ceres's six.
pub const LOADED: [RoomId; 7] = [
    MORPH_BALL_ROOM,
    CERES_ELEVATOR_ROOM,
    FALLING_TILE_ROOM,
    MAGNET_STAIRS_ROOM,
    DEAD_SCIENTIST_ROOM,
    ESCAPE_ROOM_58,
    CERES_RIDLEY_ROOM,
];

/// Where the original keeps room `id`: its header, the key the decoders and the work RAM's
/// room pointer name it by (verification only, K1).
#[must_use]
pub fn key(id: RoomId) -> Option<RoomKey> {
    PLACES
        .iter()
        .find_map(|&(known, pointer)| (known == id).then(|| RoomKey::from_room_pointer(pointer)))
}

/// The registered room whose header is at `key`.
#[must_use]
pub fn id(key: RoomKey) -> Option<RoomId> {
    PLACES
        .iter()
        .find_map(|&(id, pointer)| (RoomKey::from_room_pointer(pointer) == key).then_some(id))
}

/// The original's place for the registered tileset `id`: its index in the tileset table, which
/// the work RAM's tileset and the tile tables name it by (verification only, K1).
#[must_use]
pub fn tileset_index(id: TilesetId) -> Option<TilesetIndex> {
    TILESETS
        .iter()
        .find_map(|&(known, index)| (known == id).then_some(index))
}

/// The registered doorway whose door header is at `at`.
#[must_use]
pub fn doorway(at: RomAddress) -> Option<DoorwayId> {
    DOORWAYS.iter().find_map(|&(doorway, pointer)| {
        (RomAddress::new(DOOR_BANK, pointer) == at).then_some(doorway)
    })
}

/// The native pointer that identifies an imported doorway in observations.
#[must_use]
pub fn doorway_pointer(door: DoorwayId) -> Option<u16> {
    DOORWAYS
        .iter()
        .find_map(|&(id, pointer)| (id == door).then_some(pointer))
}

/// Where the original keeps what a version of a room loads that the work RAM names by its
/// place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VersionPlaces {
    /// Its state header, which the work RAM's room state pointer names.
    pub state: RomAddress,
    /// Its PLMs' scroll change lists, which their room arguments name.
    pub scroll_lists: ScrollLists,
}

/// Where the original keeps each version of room `id`, in the record's order: the conditional
/// versions, then the default (verification only, K1).
///
/// # Errors
///
/// [`Refused`] if the room isn't registered or doesn't decode.
pub fn version_places(rom: Lorom<'_>, id: RoomId) -> Result<Vec<VersionPlaces>, Refused> {
    let decoded = decode(rom, id)?;
    Ok(decoded
        .states()
        .map(|(_, state)| VersionPlaces {
            state: state.at,
            scroll_lists: state.scroll_lists.clone(),
        })
        .collect())
}

/// Registered room `id`, decoded.
fn decode(rom: Lorom<'_>, id: RoomId) -> Result<room::Room, Refused> {
    let key = key(id).ok_or_else(|| room_refusal(id, "registry", Why::Unknown))?;
    room::decode(rom, key).map_err(|error| error.in_record(&format!("world room {}", id.0)))
}

/// The rooms `ids`, in order, from `rom`, with the doorways their doors lead through.
///
/// # Errors
///
/// [`Refused`] if an id isn't registered or repeats, or its room doesn't decode or names a
/// room, a doorway, a tileset or a boss we have no id for.
pub fn import(rom: Lorom<'_>, ids: &[RoomId]) -> Result<World, Refused> {
    let mut doorways = BTreeMap::new();
    let rooms = ids
        .iter()
        .map(|&id| from_decoded(rom, id, decode(rom, id)?, &mut doorways))
        .collect::<Result<Vec<_>, _>>()?;
    World::new(rooms, doorways.into_values().collect())
        .map_err(|error| Refused::new(&format!("world {error:?}"), Why::Layout))
}

/// The door header of the door at `place` in `list`: the list holds a word a door.
fn door_header(rom: Lorom<'_>, list: &room::DoorList, place: usize) -> Option<RomAddress> {
    let at = list.at.advance(place.checked_mul(2)?)?;
    let read = Reader::new(rom, "door header");
    Some(RomAddress::new(DOOR_BANK, read.word(at).ok()?))
}

/// The original's door code, by its pointer in the room bank, for each `DoorRule`; no code is 0.
const DOOR_RULES: [(u16, DoorRule); 3] = [
    (0, DoorRule::Nothing),
    (0xe4e0, DoorRule::ToCeresElevatorShaft),
    (0xe513, DoorRule::FromCeresElevatorShaft),
];

/// The original's room setup code, by its pointer in the room bank, for each `RoomSetup`.
const SETUPS: [(u16, RoomSetup); 5] = [
    (0x91bc, RoomSetup::Nothing),
    (0x91d5, RoomSetup::Nothing),
    (0xc96e, RoomSetup::CeresHazeDoorShut { top: [15, 38] }),
    (0xc976, RoomSetup::CeresHaze),
    (0xc97b, RoomSetup::CeresRidleyHaze),
];

/// The last word of a door header names the rule that runs for the doorway.
fn door_rule(read: Reader<'_>, at: RomAddress) -> Result<DoorRule, Refused> {
    let pointer = read.word(read.advance(at, 10)?)?;
    DOOR_RULES
        .iter()
        .find_map(|&(known, rule)| (known == pointer).then_some(rule))
        .ok_or_else(|| read.refused(Why::Unknown))
}

/// The passage's content in a door header: direction, destination screens and speed in
/// 1/256 pixels per frame. A negative speed leaves the passage's own speed in use.
fn arrival(read: Reader<'_>, at: RomAddress) -> Result<Arrival, Refused> {
    let [
        _,
        _,
        _,
        direction,
        _,
        _,
        screen_x,
        screen_y,
        speed_low,
        speed_high,
    ] = read.array(at)?;
    // Only the low two bits choose the way; the closing cap is a separate owner's flag.
    let way = match (direction & 1 != 0, direction & 2 != 0) {
        (false, false) => Heading::Right,
        (true, false) => Heading::Left,
        (false, true) => Heading::Down,
        (true, true) => Heading::Up,
    };
    let speed = i16::from_le_bytes([speed_low, speed_high]);
    Ok(Arrival {
        way,
        view: Pair {
            x: ScreenCoordinate(screen_x),
            y: ScreenCoordinate(screen_y),
        },
        speed: u32::try_from(speed)
            .ok()
            .map(|speed| core::num::Wrapping(speed << 8)),
    })
}

/// The record of the decoded room `decoded`, under `id`, adding the doorways its doors lead
/// through to `doorways`.
fn from_decoded(
    rom: Lorom<'_>,
    id: RoomId,
    decoded: room::Room,
    doorways: &mut BTreeMap<DoorwayId, Doorway>,
) -> Result<Room, Refused> {
    let doors = decoded
        .doors
        .doors
        .iter()
        .enumerate()
        .map(|(place, &door)| match door {
            room::Door::ToRoom(key) => {
                let destination = self::id(key).ok_or_else(|| {
                    room_refusal(id, &format!("door {place} destination"), Why::Unknown)
                })?;
                let at = door_header(rom, &decoded.doors, place).ok_or_else(|| {
                    room_refusal(id, &format!("door {place} doorway"), Why::Unknown)
                })?;
                let doorway = doorway(at).ok_or_else(|| {
                    room_refusal(id, &format!("door {place} doorway"), Why::Unknown)
                })?;
                doorways.insert(
                    doorway,
                    Doorway {
                        id: doorway,
                        room: destination,
                        arrival: arrival(
                            Reader::new(rom, &format!("doorway {} arrival", doorway.0)),
                            at,
                        )?,
                        rule: door_rule(
                            Reader::new(rom, &format!("doorway {} rule", doorway.0)),
                            at,
                        )?,
                    },
                );
                Ok(world::Door::To(doorway))
            }
            room::Door::Nowhere => Ok(world::Door::Nowhere),
            room::Door::HeaderInRam(_) => Err(room_refusal(
                id,
                &format!("door {place} header"),
                Why::Layout,
            )),
        })
        .collect::<Result<Vec<_>, _>>()?;
    let conditional = decoded
        .conditional
        .into_iter()
        .map(|entry| {
            Ok(Conditional {
                condition: condition(id, entry.condition)?,
                version: version(rom, id, decoded.size, entry.state)?,
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Room {
        id,
        place: MapPlace {
            area: decoded.area,
            x: decoded.map_position.x,
            y: decoded.map_position.y,
        },
        size: decoded.size,
        scrollers: decoded.scrollers,
        item_lighting: item_lighting(decoded.cre),
        doors,
        conditional,
        default: version(rom, id, decoded.size, decoded.default)?,
    })
}

/// Decode only the item-colour flag; other CRE flags remain in the edge room data.
const fn item_lighting(cre: u8) -> world::ItemLighting {
    const ITEMS_DARK: u8 = 1;
    if cre & ITEMS_DARK == 0 {
        world::ItemLighting::Lit
    } else {
        world::ItemLighting::Dark
    }
}

/// The record's condition for room `room`'s decoded `condition`.
fn condition(room: RoomId, condition: room::Condition) -> Result<world::Condition, Refused> {
    let defeated = |bits: BossBits| {
        bits.kinds()
            .map(world::Condition::Defeated)
            .ok_or_else(|| room_refusal(room, "boss condition", Why::Unknown))
    };
    match condition {
        room::Condition::Door(at) => doorway(at)
            .map(world::Condition::EnteredBy)
            .ok_or_else(|| room_refusal(room, "doorway condition", Why::Unknown)),
        room::Condition::MainAreaBossDead => defeated(BossBits::MAIN_BOSS),
        room::Condition::Event(event) => Ok(world::Condition::Happened(event)),
        room::Condition::BossDead(bits) => defeated(bits),
        room::Condition::MorphBall => Ok(world::Condition::Has(Item::MorphBall)),
        room::Condition::MorphBallAndMissiles => Ok(world::Condition::MorphBallAndMissiles),
        room::Condition::PowerBombs => Ok(world::Condition::PowerBombs),
        room::Condition::SpeedBooster => Ok(world::Condition::Has(Item::SpeedBooster)),
    }
}

/// The version a decoded state of room `room`, of `size`, loads.
fn version(
    image: Lorom<'_>,
    room: RoomId,
    size: Screens,
    state: RoomState,
) -> Result<Version, Refused> {
    let index = TilesetIndex(state.tileset);
    let tileset = TILESETS
        .iter()
        .find_map(|&(id, known)| (known == index).then_some(id))
        .ok_or_else(|| room_refusal(room, "tileset", Why::Unknown))?;
    let back = if state.layers.layer2.is_some() {
        Back::Level
    } else {
        Back::Background
    };
    if state.layers.layer1.len() != size.blocks() {
        return Err(room_refusal(room, "level size", Why::Layout));
    }
    if state.scroll_areas.len() < usize::from(size.width).wrapping_mul(usize::from(size.height)) {
        return Err(room_refusal(room, "scroll size", Why::Layout));
    }
    let in_room = |error: Refused| error.in_record(&format!("room {}", room.0));
    let setup = SETUPS
        .iter()
        .find_map(|&(pointer, setup)| {
            (RomAddress::new(ROOM_BANK, pointer) == state.setup_code).then_some(setup)
        })
        .ok_or_else(|| room_refusal(room, "setup", Why::Unknown))?;
    Ok(Version {
        level: state.layers.layer1,
        scrolls: state.scroll_areas,
        tileset,
        back,
        plms: state.plms,
        enemies: crate::actors::graphics_set(image, state.enemy_set).map_err(in_room)?,
        starting_enemy_tiles: if room == CERES_ELEVATOR_ROOM {
            crate::actors::starting_enemy_tiles(image, state.enemy_set).map_err(in_room)?
        } else {
            Vec::new()
        },
        door_enemy_tiles: if room == CERES_RIDLEY_ROOM {
            crate::actors::door_enemy_tiles(image, state.enemy_set).map_err(in_room)?
        } else {
            Vec::new()
        },
        ceres_doors: crate::actors::ceres_doors(image, state.enemy_population).map_err(in_room)?,
        ceres_ridley: crate::actors::ceres_ridley(image, state.enemy_population)
            .map_err(in_room)?,
        ceres_vents: crate::actors::ceres_vents(image, state.enemy_population).map_err(in_room)?,
        setup,
    })
}

fn room_refusal(room: RoomId, record: &str, why: Why) -> Refused {
    Refused::new(&format!("room {} {record}", room.0), why)
}

#[cfg(test)]
mod tests;
