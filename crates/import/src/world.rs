use std::collections::BTreeMap;

use crate::plm::ScrollLists;
use crate::reader::{Reader, Refused, Why};
use crate::rom::{Lorom, RomAddress};
use crate::room::{self, BossBits, DOOR_BANK, ROOM_BANK, RoomKey, RoomState};
use crate::tileset::TilesetIndex;
use data::assets::actors::EnemySheets;
use data::assets::start::Starts;
use data::assets::tilesets::{
    BRINSTAR, CERES, CERES_ELEVATOR, CERES_ELEVATOR_ESCAPE, CERES_ESCAPE, CERES_RIDLEY,
    CERES_RIDLEY_ESCAPE,
};
use data::assets::world::doorways::{
    dead_scientist, elevator, escape_58, falling_tile, magnet_stairs, morph_ball, ridley,
};
use data::assets::world::rooms::{
    BLUE_BRINSTAR_ELEVATOR, CERES_ELEVATOR_ROOM, CERES_RIDLEY_ROOM, CONSTRUCTION_ZONE,
    DEAD_SCIENTIST_ROOM, ESCAPE_ROOM_58, FALLING_TILE_ROOM, GREEN_HILL_ZONE, MAGNET_STAIRS_ROOM,
    MORPH_BALL_ROOM,
};
use data::assets::world::{
    self, Arrival, Back, Conditional, DoorRule, Doorway, Heading, Item, MapPlace, Pair, Room,
    RoomSetup, ScreenCoordinate, VentMount, Version, World,
};
use data::level::{Block, BlockKind};
use data::room::{Area, MapPosition, Screens};
use rooms::loader::{RoomId, TilesetId};
use types::DoorwayId;
use types::keyed::Row;

pub const LOADED: [RoomId; 7] = [
    MORPH_BALL_ROOM,
    CERES_ELEVATOR_ROOM,
    FALLING_TILE_ROOM,
    MAGNET_STAIRS_ROOM,
    DEAD_SCIENTIST_ROOM,
    ESCAPE_ROOM_58,
    CERES_RIDLEY_ROOM,
];
#[must_use]
pub const fn room_name(id: RoomId) -> Option<&'static str> {
    match id {
        MORPH_BALL_ROOM => Some("Morph Ball Room"),
        CERES_ELEVATOR_ROOM => Some("Ceres Elevator Room"),
        FALLING_TILE_ROOM => Some("Falling Tile Room"),
        MAGNET_STAIRS_ROOM => Some("Magnet Stairs Room"),
        DEAD_SCIENTIST_ROOM => Some("Dead Scientist Room"),
        ESCAPE_ROOM_58 => Some("58 Escape Room"),
        CERES_RIDLEY_ROOM => Some("Ceres Ridley's Room"),
        GREEN_HILL_ZONE => Some("Green Hill Zone"),
        CONSTRUCTION_ZONE => Some("Construction Zone"),
        BLUE_BRINSTAR_ELEVATOR => Some("Blue Brinstar Elevator Room"),
        _ => None,
    }
}

pub(crate) fn check_cartridge(world: &World) -> Result<(), Refused> {
    for id in LOADED {
        let _ = world
            .room(id)
            .ok_or_else(|| room_refusal(id, "required room", Why::Unknown))?;
    }
    for entry in DOORWAYS {
        let _ = world
            .doorway(entry.id)
            .ok_or_else(|| Refused::new(&format!("doorway {}", entry.id.0), Why::Unknown))?;
    }
    let outside: std::collections::BTreeSet<_> = world.outside_rooms().collect();
    if outside
        != [GREEN_HILL_ZONE, CONSTRUCTION_ZONE, BLUE_BRINSTAR_ELEVATOR]
            .into_iter()
            .collect()
    {
        return Err(Refused::new("cartridge outside destinations", Why::Layout));
    }
    Ok(())
}

struct NativeLocation<Id, Address> {
    id: Id,
    address: Address,
}

impl<Id, Address> NativeLocation<Id, Address> {
    const fn new(id: Id, address: Address) -> Self {
        Self { id, address }
    }
}

#[derive(Clone, Copy)]
enum EnemyTiles {
    None,
    Initial,
    Passage,
}

#[derive(Clone, Copy)]
struct NativeRoom {
    id: RoomId,
    address: u16,
    enemy_tiles: EnemyTiles,
}

impl NativeRoom {
    const fn new(id: RoomId, address: u16, enemy_tiles: EnemyTiles) -> Self {
        Self {
            id,
            address,
            enemy_tiles,
        }
    }

    fn decode(self, rom: Lorom<'_>) -> Result<room::Room, Refused> {
        room::decode(rom, RoomKey::from_room_pointer(self.address))
            .map_err(|error| error.in_record(&format!("world room {}", self.id.0)))
    }
}

fn native_room(id: RoomId) -> Option<NativeRoom> {
    PLACES.iter().find(|entry| entry.id == id).copied()
}

const PLACES: [NativeRoom; 10] = [
    NativeRoom::new(MORPH_BALL_ROOM, 0x9e9f, EnemyTiles::None),
    NativeRoom::new(CERES_ELEVATOR_ROOM, 0xdf45, EnemyTiles::Initial),
    NativeRoom::new(FALLING_TILE_ROOM, 0xdf8d, EnemyTiles::None),
    NativeRoom::new(MAGNET_STAIRS_ROOM, 0xdfd7, EnemyTiles::None),
    NativeRoom::new(DEAD_SCIENTIST_ROOM, 0xe021, EnemyTiles::None),
    NativeRoom::new(ESCAPE_ROOM_58, 0xe06b, EnemyTiles::None),
    NativeRoom::new(CERES_RIDLEY_ROOM, 0xe0b5, EnemyTiles::Passage),
    NativeRoom::new(GREEN_HILL_ZONE, 0x9e52, EnemyTiles::None),
    NativeRoom::new(CONSTRUCTION_ZONE, 0x9f11, EnemyTiles::None),
    NativeRoom::new(BLUE_BRINSTAR_ELEVATOR, 0x97b5, EnemyTiles::None),
];

const DOORWAYS: [NativeLocation<DoorwayId, u16>; 13] = [
    NativeLocation::new(morph_ball::TO_GREEN_HILL, 0x8e9e),
    NativeLocation::new(morph_ball::TO_CONSTRUCTION, 0x8eaa),
    NativeLocation::new(morph_ball::TO_ELEVATOR, 0x8eb6),
    NativeLocation::new(elevator::TO_FALLING_TILE, 0xab4c),
    NativeLocation::new(falling_tile::TO_ELEVATOR, 0xab58),
    NativeLocation::new(falling_tile::TO_MAGNET_STAIRS, 0xab64),
    NativeLocation::new(magnet_stairs::TO_FALLING_TILE, 0xab70),
    NativeLocation::new(magnet_stairs::TO_DEAD_SCIENTIST, 0xab7c),
    NativeLocation::new(dead_scientist::TO_MAGNET_STAIRS, 0xab88),
    NativeLocation::new(dead_scientist::TO_ESCAPE_58, 0xab94),
    NativeLocation::new(escape_58::TO_DEAD_SCIENTIST, 0xaba0),
    NativeLocation::new(escape_58::TO_RIDLEY, 0xabac),
    NativeLocation::new(ridley::TO_ESCAPE_58, 0xabb8),
];

const TILESETS: [NativeLocation<TilesetId, TilesetIndex>; 7] = [
    NativeLocation::new(BRINSTAR, TilesetIndex(6)),
    NativeLocation::new(CERES, TilesetIndex(15)),
    NativeLocation::new(CERES_ESCAPE, TilesetIndex(16)),
    NativeLocation::new(CERES_ELEVATOR, TilesetIndex(17)),
    NativeLocation::new(CERES_ELEVATOR_ESCAPE, TilesetIndex(18)),
    NativeLocation::new(CERES_RIDLEY, TilesetIndex(19)),
    NativeLocation::new(CERES_RIDLEY_ESCAPE, TilesetIndex(20)),
];

#[must_use]
pub fn key(id: RoomId) -> Option<RoomKey> {
    native_room(id).map(|entry| RoomKey::from_room_pointer(entry.address))
}

#[must_use]
pub fn id(key: RoomKey) -> Option<RoomId> {
    PLACES
        .iter()
        .find(|entry| RoomKey::from_room_pointer(entry.address) == key)
        .map(|entry| entry.id)
}

#[must_use]
pub fn tileset_index(id: TilesetId) -> Option<TilesetIndex> {
    TILESETS
        .iter()
        .find(|entry| entry.id == id)
        .map(|entry| entry.address)
}

#[must_use]
pub fn doorway(at: RomAddress) -> Option<DoorwayId> {
    DOORWAYS
        .iter()
        .find(|entry| RomAddress::new(DOOR_BANK, entry.address) == at)
        .map(|entry| entry.id)
}

#[must_use]
pub fn doorway_pointer(door: DoorwayId) -> Option<u16> {
    DOORWAYS
        .iter()
        .find(|entry| entry.id == door)
        .map(|entry| entry.address)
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
        .into_iter()
        .map(|state| VersionPlaces {
            state: state.at,
            scroll_lists: state.scroll_lists.clone(),
        })
        .collect())
}

fn configured_room(id: RoomId) -> Result<NativeRoom, Refused> {
    native_room(id).ok_or_else(|| room_refusal(id, "registry", Why::Unknown))
}

fn decode(rom: Lorom<'_>, id: RoomId) -> Result<room::Room, Refused> {
    configured_room(id)?.decode(rom)
}

struct ImportedWorld {
    enemy_sheets: EnemySheets,
    doorways: BTreeMap<DoorwayId, Doorway>,
}

fn import_room(rom: Lorom<'_>, id: RoomId, imported: &mut ImportedWorld) -> Result<Room, Refused> {
    let configuration = configured_room(id)?;
    let name = room_name(id).ok_or_else(|| room_refusal(id, "room name", Why::Unknown))?;
    from_decoded(
        rom,
        NamedRoom {
            configuration,
            name,
        },
        configuration.decode(rom)?,
        imported,
    )
}

pub fn import(rom: Lorom<'_>, ids: &[RoomId]) -> Result<World, Refused> {
    let mut imported = ImportedWorld {
        doorways: BTreeMap::new(),
        enemy_sheets: EnemySheets::new(),
    };
    let rooms = ids
        .iter()
        .map(|&key| {
            Ok(Row {
                key,
                value: import_room(rom, key, &mut imported)?,
            })
        })
        .collect::<Result<Vec<_>, Refused>>()?;
    World::with_enemy_sheets(
        rooms,
        imported
            .doorways
            .into_iter()
            .map(|(key, value)| Row {
                key,
                value: resolve_destination(value, ids),
            })
            .collect(),
        imported.enemy_sheets,
    )
    .map_err(|error| Refused::new(&format!("world {error:?}"), Why::Layout))
}

fn resolve_destination(doorway_record: Doorway, ids: &[RoomId]) -> Doorway {
    let destination = match doorway_record.destination {
        world::Destination::Outside { room, doorway } if ids.contains(&room) => {
            world::Destination::Room { room, doorway }
        }
        world::Destination::Outside { room, doorway } => {
            world::Destination::Outside { room, doorway }
        }
        world::Destination::Room { room, doorway } => world::Destination::Room { room, doorway },
    };
    Doorway {
        destination,
        ..doorway_record
    }
}

fn door_rule(read: Reader<'_>, at: RomAddress) -> Result<DoorRule, Refused> {
    let pointer = read.word(read.advance(at, 10)?)?;
    match pointer {
        0 => Ok(DoorRule::Nothing),
        0xe4e0 => Ok(DoorRule::ToCeresShaft),
        0xe513 => Ok(DoorRule::FromCeresShaft),
        _ => Err(read.refused(Why::Unknown)),
    }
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

struct NativeDoor {
    from: RoomId,
    list: RomAddress,
    place: usize,
}

impl NativeDoor {
    fn read(self, rom: Lorom<'_>, key: RoomKey) -> Result<world::DoorwayRow, Refused> {
        let Self { from, list, place } = self;
        let missing_destination =
            || room_refusal(from, &format!("door {place} destination"), Why::Unknown);
        let destination = id(key).ok_or_else(missing_destination)?;
        let missing_doorway = || room_refusal(from, &format!("door {place} doorway"), Why::Unknown);
        let pointer_at = place
            .checked_mul(2)
            .and_then(|offset| list.advance(offset))
            .ok_or_else(missing_doorway)?;
        let pointer = Reader::new(rom, "door header")
            .word(pointer_at)
            .ok()
            .ok_or_else(missing_doorway)?;
        let at = RomAddress::new(DOOR_BANK, pointer);
        let doorway = doorway(at).ok_or_else(missing_doorway)?;
        let arrival = arrival(
            Reader::new(rom, &format!("doorway {} arrival", doorway.0)),
            at,
        )?;
        let rule = door_rule(Reader::new(rom, &format!("doorway {} rule", doorway.0)), at)?;
        Ok(Row {
            key: doorway,
            value: Doorway {
                escape_route: if doorway == falling_tile::TO_ELEVATOR {
                    rooms::doors::EscapeRoute::FallingTiles
                } else {
                    rooms::doors::EscapeRoute::Elsewhere
                },
                destination: world::Destination::Outside {
                    room: destination,
                    doorway,
                },
                arrival,
                rule,
            },
        })
    }
}

impl ImportedWorld {
    fn door(
        &mut self,
        rom: Lorom<'_>,
        native: NativeDoor,
        door: room::Door,
    ) -> Result<world::PlacedDoor, Refused> {
        let exit = match door {
            room::Door::ToRoom(key) => {
                let doorway = native.read(rom, key)?;
                let id = doorway.key;
                let _ = self.doorways.insert(id, doorway.value);
                Ok(world::Door::To(id))
            }
            room::Door::Nowhere => Ok(world::Door::Nowhere),
            room::Door::HeaderInRam(_) => {
                let NativeDoor { from, place, .. } = native;
                Err(room_refusal(
                    from,
                    &format!("door {place} header"),
                    Why::Layout,
                ))
            }
        }?;
        Ok(world::PlacedDoor {
            exit,
            footprint: Vec::new(),
        })
    }
}

struct NamedRoom<'a> {
    configuration: NativeRoom,
    name: &'a str,
}

fn from_decoded(
    rom: Lorom<'_>,
    NamedRoom {
        configuration,
        name,
    }: NamedRoom<'_>,
    decoded: room::Room,
    imported: &mut ImportedWorld,
) -> Result<Room, Refused> {
    let from = configuration.id;
    let mut doors = placed_doors(rom, from, &decoded.doors, imported)?;
    let source = VersionSource {
        room: configuration,
        size: decoded.size,
    };
    let mut conditional = decoded
        .conditional
        .into_iter()
        .map(|entry| conditional_version(rom, source, entry, &mut imported.enemy_sheets))
        .collect::<Result<Vec<Conditional>, Refused>>()?;
    let mut default = version(rom, source, decoded.default, &mut imported.enemy_sheets)?;
    place_version_doors(source, &mut conditional, &mut default, &mut doors)?;
    Ok(Room {
        name: name.to_owned(),
        place: map_place(decoded.area, decoded.map_position),
        size: decoded.size,
        scrollers: decoded.scrollers,
        item_lighting: item_lighting(decoded.cre),
        doors,
        conditional,
        default,
    })
}

fn place_version_doors(
    source: VersionSource,
    conditional: &mut [Conditional],
    default: &mut Version,
    doors: &mut [world::PlacedDoor],
) -> Result<(), Refused> {
    let width = usize::from(source.size.blocks_across());
    for (place, version) in conditional
        .iter_mut()
        .map(|entry| &mut entry.version)
        .chain(std::iter::once(default))
        .enumerate()
    {
        door_footprints(&mut version.level, doors, width, place)
            .map_err(|why| room_refusal(source.room.id, "door footprint", why))?;
    }
    Ok(())
}

fn placed_doors(
    rom: Lorom<'_>,
    from: RoomId,
    doors: &room::DoorList,
    imported: &mut ImportedWorld,
) -> Result<Vec<world::PlacedDoor>, Refused> {
    let list = doors.at;
    doors
        .doors
        .iter()
        .enumerate()
        .map(|(place, &door)| imported.door(rom, NativeDoor { from, list, place }, door))
        .collect()
}

const fn map_place(area: Area, position: MapPosition) -> MapPlace {
    MapPlace {
        area,
        x: position.x,
        y: position.y,
    }
}

fn conditional_version(
    rom: Lorom<'_>,
    source: VersionSource,
    entry: room::ConditionalState,
    enemy_sheets: &mut EnemySheets,
) -> Result<Conditional, Refused> {
    Ok(Conditional {
        condition: condition(source.room.id, entry.condition)?,
        version: version(rom, source, entry.state, enemy_sheets)?,
    })
}

fn door_footprints(
    level: &mut [Block],
    doors: &mut [world::PlacedDoor],
    width: usize,
    version: usize,
) -> Result<(), Why> {
    for (index, block) in level.iter_mut().enumerate() {
        if let BlockKind::Door(types::room_cell::DoorMark {
            door: types::room_cell::DoorPlace(place),
            flag,
        }) = block.kind
        {
            let door = doors.get_mut(usize::from(place)).ok_or(Why::Layout)?;
            let cell = door_cell(index, width).ok_or(Why::Layout)?;
            door.footprint.push(world::DoorCellPlacement {
                version,
                cell,
                flag,
            });
            block.retype(BlockKind::default());
        }
    }
    Ok(())
}

fn door_cell(index: usize, width: usize) -> Option<types::Cell> {
    Some(types::Cell {
        x: u16::try_from(index.checked_rem(width)?).ok()?,
        y: u16::try_from(index.checked_div(width)?).ok()?,
    })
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
        room::Condition::AreaBossDead => defeated(BossBits::MAIN_BOSS),
        room::Condition::Event(event) => Ok(world::Condition::Happened(event)),
        room::Condition::BossDead(bits) => defeated(bits),
        room::Condition::MorphBall => Ok(world::Condition::Has(Item::MorphBall)),
        room::Condition::MorphWithMissiles => Ok(world::Condition::MorphWithMissiles),
        room::Condition::PowerBombs => Ok(world::Condition::PowerBombs),
        room::Condition::SpeedBooster => Ok(world::Condition::Has(Item::SpeedBooster)),
    }
}

#[derive(Clone, Copy)]
struct VersionSource {
    room: NativeRoom,
    size: Screens,
}

impl VersionSource {
    fn validate_shape(self, state: &RoomState) -> Result<(), Refused> {
        let Self {
            room: NativeRoom { id: room, .. },
            size,
        } = self;
        if state.layers.layer1.len() == size.blocks() {
            Ok(())
        } else {
            Err(room_refusal(room, "level size", Why::Layout))
        }?;
        let screens = size.count();
        if state.scroll_areas.len() >= screens {
            Ok(())
        } else {
            Err(room_refusal(room, "scroll size", Why::Layout))
        }
    }
}

struct EnemyTileLoads {
    starting_enemy_tiles: Vec<data::assets::actors::EnemyTilePatch>,
    door_enemy_tiles: Vec<data::assets::actors::DoorEnemyTiles>,
}

fn version(
    image: Lorom<'_>,
    source: VersionSource,
    state: RoomState,
    enemy_sheets: &mut EnemySheets,
) -> Result<Version, Refused> {
    let room = source.room.id;
    let tileset = tileset_id(room, TilesetIndex(state.tileset))?;
    let back = match state.layers.layer2 {
        Some(_) => Back::Level,
        None => Back::Background,
    };
    source.validate_shape(&state)?;
    let in_room = |error: Refused| error.in_record(&format!("room {}", room.0));
    let setup = room_setup(room, state.setup_code)?;
    let music = data::assets::music::room_music(state.music.data, state.music.track)
        .ok_or_else(|| room_refusal(room, "music", Why::Unknown))?;
    let enemies = crate::actors::graphics_set(image, state.enemy_set).map_err(in_room)?;
    let EnemyTileLoads {
        starting_enemy_tiles,
        door_enemy_tiles,
    } = enemy_tile_loads(image, source.room, state.enemy_set, enemy_sheets)?;
    Ok(Version {
        music,
        level: state.layers.layer1,
        scrolls: state.scroll_areas,
        tileset,
        back,
        plms: state.plms,
        enemies,
        starting_enemy_tiles,
        door_enemy_tiles,
        population: crate::actors::room_population(image, state.enemy_population)
            .map_err(in_room)?,
        setup,
    })
}

fn tileset_id(room: RoomId, index: TilesetIndex) -> Result<TilesetId, Refused> {
    TILESETS
        .iter()
        .find(|entry| entry.address == index)
        .map(|entry| entry.id)
        .ok_or_else(|| room_refusal(room, "tileset", Why::Unknown))
}

fn room_setup(room: RoomId, setup_code: RomAddress) -> Result<RoomSetup, Refused> {
    match (setup_code.bank, setup_code.offset) {
        (ROOM_BANK, 0x91bc | 0x91d5) => Ok(RoomSetup::Nothing),
        (ROOM_BANK, 0xc96e) => Ok(RoomSetup::ShutHazeDoor { top: [15, 38] }),
        (ROOM_BANK, 0xc976) => Ok(RoomSetup::CeresHaze),
        (ROOM_BANK, 0xc97b) => Ok(RoomSetup::CeresRidleyHaze),
        _ => Err(room_refusal(room, "setup", Why::Unknown)),
    }
}

fn enemy_tile_loads(
    image: Lorom<'_>,
    native: NativeRoom,
    enemy_set: RomAddress,
    enemy_sheets: &mut EnemySheets,
) -> Result<EnemyTileLoads, Refused> {
    let in_room = |error: Refused| error.in_record(&format!("room {}", native.id.0));
    Ok(match native.enemy_tiles {
        EnemyTiles::None => EnemyTileLoads {
            starting_enemy_tiles: Vec::new(),
            door_enemy_tiles: Vec::new(),
        },
        EnemyTiles::Initial => EnemyTileLoads {
            starting_enemy_tiles: crate::actors::starting_enemy_tiles(
                image,
                enemy_set,
                enemy_sheets,
            )
            .map_err(in_room)?,
            door_enemy_tiles: Vec::new(),
        },
        EnemyTiles::Passage => EnemyTileLoads {
            starting_enemy_tiles: Vec::new(),
            door_enemy_tiles: crate::actors::door_enemy_tiles(image, enemy_set, enemy_sheets)
                .map_err(in_room)?,
        },
    })
}

pub fn check_mounted_vents(world: &World, starts: &Starts) -> Result<(), Refused> {
    let invalid = world
        .rooms()
        .filter(|room| has_mounted_vents(&room.value))
        .find(|room| has_invalid_entry(world, starts, room.key));
    match invalid {
        Some(room) => Err(room_refusal(room.key, "mounted vent entry", Why::Layout)),
        None => Ok(()),
    }
}

fn has_invalid_entry(world: &World, starts: &Starts, room: RoomId) -> bool {
    world.doorways().any(|doorway| {
        doorway.value.destination.room() == room && !is_shaft_turn(world, doorway.key)
    }) || key(room).is_none()
        || !starts
            .entering(room)
            .all(|place| matches!(place.value.doorway, Some(door) if is_shaft_turn(world, door)))
}

fn is_shaft_turn(world: &World, door: DoorwayId) -> bool {
    matches!(world.doorway(door), Some(doorway) if doorway.rule == DoorRule::ToCeresShaft)
}

fn has_mounted_vents(room: &Room) -> bool {
    room.conditional
        .iter()
        .map(|entry| &entry.version)
        .chain(std::iter::once(&room.default))
        .flat_map(|version| &version.population)
        .any(is_shaft_vent)
}

const fn is_shaft_vent(entry: &world::PopulationEntry) -> bool {
    matches!(
        entry.family,
        world::ActorFamily::Vent(VentMount::ShaftLeft | VentMount::ShaftRight)
    )
}

fn room_refusal(room: RoomId, record: &str, why: Why) -> Refused {
    Refused::new(&format!("room {} {record}", room.0), why)
}

#[cfg(test)]
mod tests;
