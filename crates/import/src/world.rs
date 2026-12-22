use std::collections::BTreeMap;

use crate::plm::ScrollLists;
use crate::reader::{Reader, Refused, Why};
use crate::rom::{Lorom, RomAddress};
use crate::room::{self, BossBits, RoomState};
use crate::tileset::TilesetIndex;
use data::assets::actors::EnemySheets;
use data::assets::start::Starts;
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
pub use data::assets::world::rooms::LOADED;
use data::assets::world::rooms::{
    BLUE_BRINSTAR_ELEVATOR_ROOM, CERES_ELEVATOR_ROOM, CERES_RIDLEY_ROOM, CONSTRUCTION_ZONE,
    DEAD_SCIENTIST_ROOM, ESCAPE_ROOM_58, FALLING_TILE_ROOM, GREEN_HILL_ZONE, MAGNET_STAIRS_ROOM,
    MORPH_BALL_ROOM,
};
use data::assets::world::{
    self, Arrival, Back, Conditional, DoorRule, Doorway, Heading, Item, MapPlace, Pair, Room,
    RoomSetup, ScreenCoordinate, VentMount, Version, World,
};
use data::level::{Block, BlockKind};
use data::room::{DOOR_BANK, RoomKey, Screens};
use rooms::loader::{RoomId, TilesetId};
use types::DoorwayId;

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

const ROOM_BANK: u8 = 0x8f;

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

const TILESETS: [(TilesetId, TilesetIndex); 7] = [
    (BRINSTAR, TilesetIndex(6)),
    (CERES, TilesetIndex(15)),
    (CERES_ESCAPE, TilesetIndex(16)),
    (CERES_ELEVATOR, TilesetIndex(17)),
    (CERES_ELEVATOR_ESCAPE, TilesetIndex(18)),
    (CERES_RIDLEY, TilesetIndex(19)),
    (CERES_RIDLEY_ESCAPE, TilesetIndex(20)),
];

#[must_use]
pub fn key(id: RoomId) -> Option<RoomKey> {
    PLACES
        .iter()
        .find(|(known, _)| *known == id)
        .map(|&(_, pointer)| RoomKey::from_room_pointer(pointer))
}

#[must_use]
pub fn id(key: RoomKey) -> Option<RoomId> {
    PLACES
        .iter()
        .find(|(_, pointer)| RoomKey::from_room_pointer(*pointer) == key)
        .map(|&(id, _)| id)
}

#[must_use]
pub fn tileset_index(id: TilesetId) -> Option<TilesetIndex> {
    TILESETS
        .iter()
        .find(|(known, _)| *known == id)
        .map(|&(_, index)| index)
}

#[must_use]
pub fn doorway(at: RomAddress) -> Option<DoorwayId> {
    DOORWAYS
        .iter()
        .find(|(_, pointer)| RomAddress::new(DOOR_BANK, *pointer) == at)
        .map(|&(doorway, _)| doorway)
}

#[must_use]
pub fn doorway_pointer(door: DoorwayId) -> Option<u16> {
    DOORWAYS
        .iter()
        .find(|(id, _)| *id == door)
        .map(|&(_, pointer)| pointer)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VersionPlaces {
    pub state: RomAddress,
    pub scroll_lists: ScrollLists,
}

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

fn decode(rom: Lorom<'_>, id: RoomId) -> Result<room::Room, Refused> {
    let key = key(id).ok_or_else(|| room_refusal(id, "registry", Why::Unknown))?;
    room::decode(rom, key).map_err(|error| error.in_record(&format!("world room {}", id.0)))
}

pub fn import(rom: Lorom<'_>, ids: &[RoomId]) -> Result<World, Refused> {
    let mut doorways = BTreeMap::new();
    let mut enemy_sheets = EnemySheets::new();
    let rooms = ids
        .iter()
        .map(|&id| {
            from_decoded(
                rom,
                id,
                decode(rom, id)?,
                (&mut doorways, &mut enemy_sheets),
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    World::with_enemy_sheets(rooms, doorways.into_values().collect(), enemy_sheets)
        .map_err(|error| Refused::new(&format!("world {error:?}"), Why::Layout))
}

fn door_header(rom: Lorom<'_>, list: &room::DoorList, place: usize) -> Option<RomAddress> {
    let at = list.at.advance(place.checked_mul(2)?)?;
    let read = Reader::new(rom, "door header");
    Some(RomAddress::new(DOOR_BANK, read.word(at).ok()?))
}

const DOOR_RULES: [(u16, DoorRule); 3] = [
    (0, DoorRule::Nothing),
    (0xe4e0, DoorRule::ToCeresElevatorShaft),
    (0xe513, DoorRule::FromCeresElevatorShaft),
];

const SETUPS: [(u16, RoomSetup); 5] = [
    (0x91bc, RoomSetup::Nothing),
    (0x91d5, RoomSetup::Nothing),
    (0xc96e, RoomSetup::CeresHazeDoorShut { top: [15, 38] }),
    (0xc976, RoomSetup::CeresHaze),
    (0xc97b, RoomSetup::CeresRidleyHaze),
];

fn door_rule(read: Reader<'_>, at: RomAddress) -> Result<DoorRule, Refused> {
    let pointer = read.word(read.advance(at, 10)?)?;
    DOOR_RULES
        .iter()
        .find(|(known, _)| *known == pointer)
        .map(|&(_, rule)| rule)
        .ok_or_else(|| read.refused(Why::Unknown))
}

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
    let way = match direction & 3 {
        0 => Heading::Right,
        1 => Heading::Left,
        2 => Heading::Down,
        _ => Heading::Up,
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
            .map(|amount| core::num::Wrapping(amount << 8)),
        spawn: None,
    })
}

fn from_decoded(
    rom: Lorom<'_>,
    id: RoomId,
    decoded: room::Room,
    (doorways, enemy_sheets): (&mut BTreeMap<DoorwayId, Doorway>, &mut EnemySheets),
) -> Result<Room, Refused> {
    let mut doors = decoded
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
                let _ = doorways.insert(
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
        .map(|exit| {
            exit.map(|destination| world::PlacedDoor {
                exit: destination,
                footprint: Vec::new(),
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut conditional = decoded
        .conditional
        .into_iter()
        .map(|entry| {
            Ok(Conditional {
                condition: condition(id, entry.condition)?,
                version: version(rom, (id, decoded.size), entry.state, enemy_sheets)?,
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut default = version(rom, (id, decoded.size), decoded.default, enemy_sheets)?;
    let width = usize::from(decoded.size.blocks_across());
    for (place, version) in conditional
        .iter_mut()
        .map(|entry| &mut entry.version)
        .chain(std::iter::once(&mut default))
        .enumerate()
    {
        door_footprints(&mut version.level, &mut doors, width, place)
            .ok_or_else(|| room_refusal(id, "door footprint", Why::Layout))?;
    }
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
        default,
    })
}

fn door_footprints(
    level: &mut [Block],
    doors: &mut [world::PlacedDoor],
    width: usize,
    version: usize,
) -> Option<()> {
    for (index, block) in level.iter_mut().enumerate() {
        let BlockKind::Door(mark) = block.kind else {
            continue;
        };
        let door = doors.get_mut(usize::from(mark.door.0))?;
        let cell = types::Cell {
            x: u16::try_from(index.checked_rem(width)?).ok()?,
            y: u16::try_from(index.checked_div(width)?).ok()?,
        };
        door.footprint.push(world::DoorCellPlacement {
            version,
            cell,
            flag: mark.flag,
        });
        block.kind = BlockKind::default();
    }
    Some(())
}

const fn item_lighting(cre: u8) -> world::ItemLighting {
    const ITEMS_DARK: u8 = 1;
    if cre & ITEMS_DARK == 0 {
        world::ItemLighting::Lit
    } else {
        world::ItemLighting::Dark
    }
}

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

fn version(
    image: Lorom<'_>,
    (room, size): (RoomId, Screens),
    state: RoomState,
    enemy_sheets: &mut EnemySheets,
) -> Result<Version, Refused> {
    let index = TilesetIndex(state.tileset);
    let tileset = TILESETS
        .iter()
        .find(|(_, known)| *known == index)
        .map(|&(id, _)| id)
        .ok_or_else(|| room_refusal(room, "tileset", Why::Unknown))?;
    let back = match state.layers.layer2 {
        Some(_) => Back::Level,
        None => Back::Background,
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
        .find(|(pointer, _)| RomAddress::new(ROOM_BANK, *pointer) == state.setup_code)
        .map(|&(_, setup)| setup)
        .ok_or_else(|| room_refusal(room, "setup", Why::Unknown))?;
    Ok(Version {
        music: data::assets::music::room_music(state.music.data, state.music.track)
            .ok_or_else(|| room_refusal(room, "music", Why::Unknown))?,
        level: state.layers.layer1,
        scrolls: state.scroll_areas,
        tileset,
        back,
        plms: state.plms,
        enemies: crate::actors::graphics_set(image, state.enemy_set).map_err(in_room)?,
        starting_enemy_tiles: if room == CERES_ELEVATOR_ROOM {
            crate::actors::starting_enemy_tiles(image, state.enemy_set, enemy_sheets)
                .map_err(in_room)?
        } else {
            Vec::new()
        },
        door_enemy_tiles: if room == CERES_RIDLEY_ROOM {
            crate::actors::door_enemy_tiles(image, state.enemy_set, enemy_sheets)
                .map_err(in_room)?
        } else {
            Vec::new()
        },
        population: crate::actors::room_population(image, state.enemy_population)
            .map_err(in_room)?,
        setup,
    })
}

pub fn check_mounted_vents(world: &World, starts: &Starts) -> Result<(), Refused> {
    let turns = |door: DoorwayId| matches!(world.doorway(door), Some(doorway) if doorway.rule == DoorRule::ToCeresElevatorShaft);
    for room in world.rooms().filter(|room| holds_mounted_vents(room)) {
        let refused = || room_refusal(room.id, "mounted vent entry", Why::Layout);
        if world
            .doorways()
            .any(|doorway| doorway.room == room.id && !turns(doorway.id))
        {
            return Err(refused());
        }
        if key(room.id).is_none()
            || !starts
                .entering(room.id)
                .all(|place| matches!(place.doorway, Some(door) if turns(door)))
        {
            return Err(refused());
        }
    }
    Ok(())
}

fn holds_mounted_vents(room: &Room) -> bool {
    room.conditional
        .iter()
        .map(|entry| &entry.version)
        .chain(std::iter::once(&room.default))
        .flat_map(|version| &version.population)
        .any(|entry| {
            matches!(
                entry.family,
                world::ActorFamily::Vent(VentMount::ShaftLeft | VentMount::ShaftRight)
            )
        })
}

fn room_refusal(room: RoomId, record: &str, why: Why) -> Refused {
    Refused::new(&format!("room {} {record}", room.0), why)
}

#[cfg(test)]
mod tests;
