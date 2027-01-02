use super::{ENTRY, SOURCE, assets, authored_room, doorway, load};
use data::assets::actors::{EnemyGraphics, Species, SpriteSet};
use data::assets::art::RowColours;
use data::assets::start::{Names, StartKey, StartPlace, Starts};
use data::assets::world::{self, ScreenCoordinate};
use data::assets::world::{
    ActorFamily, Destination, Door, PlacedDoor, PopulationEntry, Room, RoomRow, Version, World,
};
use data::assets::{Content, InvalidContent, Rooms};
use data::cache::{self, ContentDigest, Fault};
use data::id::SpeciesId;
use data::room::Area;
use game::production::{AdmissionFault, Production};
use rooms::loader::TilesetId;
use types::keyed::{Row, Table};
use types::{Heading, NamedStart, Pair};

const ACTOR: SpeciesId = SpeciesId(913);
const ART: TilesetId = TilesetId(901);
const START: StartKey = StartKey {
    area: Area::Ceres,
    number: 317,
};

fn actor_species() -> actors::Species {
    let SpeciesId(number) = ACTOR;
    actors::Species(number)
}

fn start(room: rooms::loader::RoomId, door: types::DoorwayId) -> StartPlace {
    StartPlace {
        room: Some(room),
        doorway: Some(door),
        view: Pair { x: 0, y: 0 },
        samus: Pair { x: 128, y: 72 },
    }
}

fn authored(rooms: &Rooms, population: Vec<PopulationEntry>) -> RoomRow {
    let template = authored_room(rooms, 16, 16);
    RoomRow {
        key: SOURCE,
        value: Room {
            doors: Vec::from([placed_door(ENTRY)]),
            default: Version {
                tileset: ART,
                enemies: Vec::from([EnemyGraphics {
                    species: ACTOR,
                    row: SpriteSet::of::<2>(),
                }]),
                population,
                ..template.default
            },
            ..template
        },
    }
}

fn placed_door(key: types::DoorwayId) -> PlacedDoor {
    PlacedDoor {
        exit: Door::To(key),
        footprint: Vec::new(),
    }
}

fn art(rooms: &Rooms) -> Row<TilesetId, data::assets::tilesets::Tileset> {
    let tiles = rooms.tilesets.sets.iter().next().unwrap();
    Row {
        key: ART,
        value: tiles.value.clone(),
    }
}

fn actor() -> Row<SpeciesId, Species> {
    Row {
        key: ACTOR,
        value: Species {
            palette: Some(RowColours::BLACK),
        },
    }
}

fn fixture(content: Content) -> Content {
    let rooms = content.rooms;
    let row = authored(&rooms, Vec::new());
    Content {
        rooms: Rooms {
            tilesets: data::assets::tilesets::Tilesets {
                sets: Table::new(Vec::from([art(&rooms)])).unwrap(),
                ..rooms.tilesets
            },
            world: World::new(
                Vec::from([row]),
                Vec::from([doorway(ENTRY, SOURCE, Heading::Right)]),
            )
            .unwrap(),
            actors: data::assets::actors::Actors {
                species: species(),
                ..rooms.actors
            },
            starts: starts(start(SOURCE, ENTRY)),
            ..rooms
        },
        ..content
    }
}

fn species() -> Table<SpeciesId, Species> {
    Table::new(Vec::from([actor()])).unwrap()
}

fn starts(place: StartPlace) -> Starts {
    let places = Table::new(Vec::from([Row {
        key: START,
        value: place,
    }]))
    .unwrap();
    Starts::new(
        places,
        Names {
            station: START,
            landing: START,
            elsewhere: None,
        },
    )
    .unwrap()
}

fn digest(content: &Content) -> ContentDigest {
    ContentDigest::of(canonical::try_to_bytes(content).unwrap().as_slice())
}

#[test]
#[ignore = "player ROM supplies the unrelated assets"]
fn authored_keys_load_through_the_same_checked_decoder_and_room_loader() {
    let original = assets();
    let pinned = cache::encode(content_cache::CARTRIDGE, &original).unwrap();
    let content = fixture(cache::decode(content_cache::CARTRIDGE, &pinned).unwrap());
    let expected = digest(&content);
    let encoded = cache::encode(expected, &content).unwrap();
    assert_eq!(
        cache::decode(content_cache::CARTRIDGE, &encoded).err(),
        Some(Fault::Fingerprint)
    );
    let restored = cache::decode(expected, &encoded).unwrap();
    assert!(restored.eq(&content), "authored content changed on load");
    let live = Production::load(expected, &encoded).unwrap();
    let plans = &live.station().unwrap().content().loader;
    assert_eq!(
        plans.named_starts[NamedStart::StationStart].unwrap().room,
        SOURCE
    );
    assert_eq!(plans.doorways.get(&ENTRY).unwrap().room, SOURCE);
    assert_eq!(
        plans.tilesets.get_key_value(&ART).map(|(key, _)| *key),
        Some(ART)
    );
    assert_eq!(
        plans.species.get(&actor_species()),
        Some(&RowColours::BLACK.seen())
    );
    let placed = load(&restored.rooms, &restored.looks.door_program).unwrap();
    assert_eq!(placed.id, SOURCE);
    assert_eq!(placed.tileset, Some(ART));
    let snapshot = live.save().unwrap();
    assert_eq!(live.restore_from(&snapshot).err(), None);
    let cartridge = Production::load(content_cache::CARTRIDGE, &pinned).unwrap();
    assert_eq!(
        cartridge.restore_from(&snapshot).err(),
        Some(AdmissionFault::ContentChanged)
    );
}

#[derive(serde::Serialize)]
struct UncheckedCache {
    magic: [u8; 8],
    payload: Vec<u8>,
}

fn reject(content: &Content, expected: InvalidContent) {
    let payload = canonical::try_to_bytes(content).unwrap().into_vec();
    let digest = ContentDigest::of(&payload);
    let wire = canonical::try_to_bytes(&UncheckedCache {
        magic: *b"SMCACHE1",
        payload,
    })
    .unwrap();
    let actual = cache::decode(digest, &wire).err();
    assert!(
        actual.eq(&Some(Fault::Content(expected))),
        "cache refusal was {actual:?}"
    );
}

#[test]
#[ignore = "player ROM supplies the unrelated assets"]
fn an_authored_reference_must_resolve_even_under_its_own_digest() {
    let content = fixture(assets());
    reject(
        &with_starts(
            content.clone(),
            starts(start(rooms::loader::RoomId(910), ENTRY)),
        ),
        InvalidContent::NamedStart(NamedStart::StationStart),
    );
    reject(
        &with_starts(
            content.clone(),
            starts(start(SOURCE, types::DoorwayId(910))),
        ),
        InvalidContent::Start(START),
    );
    let missing_species = Content {
        rooms: Rooms {
            actors: data::assets::actors::Actors {
                species: Table::default(),
                ..content.rooms.actors.clone()
            },
            ..content.rooms.clone()
        },
        ..content.clone()
    };
    reject(&missing_species, InvalidContent::Species(ACTOR));
    let missing_tileset = Content {
        rooms: Rooms {
            tilesets: data::assets::tilesets::Tilesets {
                sets: Table::default(),
                ..content.rooms.tilesets
            },
            ..content.rooms
        },
        ..content
    };
    reject(&missing_tileset, InvalidContent::Tileset(ART));
}

fn with_starts(content: Content, starts: Starts) -> Content {
    Content {
        rooms: Rooms {
            starts,
            ..content.rooms
        },
        ..content
    }
}

fn with_world(content: Content, world: World) -> Content {
    Content {
        rooms: Rooms {
            world,
            ..content.rooms
        },
        ..content
    }
}

#[test]
#[ignore = "player ROM supplies the unrelated assets"]
fn a_start_doorway_must_enter_the_supplied_room() {
    let original = fixture(assets());
    let other = rooms::loader::RoomId(919);
    let source = original.rooms.world.rooms().next().unwrap().clone();
    let target = RoomRow {
        key: other,
        value: source.value.clone(),
    };
    let door = doorway(ENTRY, other, Heading::Right);
    let world = World::new(Vec::from([source, target]), Vec::from([door])).unwrap();
    let content = with_world(original, world);
    reject(&content, InvalidContent::Start(START));
}

fn with_row<K: Copy + Ord, V: Clone>(table: &Table<K, V>, row: Row<K, V>) -> Table<K, V> {
    Table::new(table.iter().cloned().chain([row]).collect()).unwrap()
}

#[test]
#[ignore = "player ROM supplies the original rows"]
fn new_keys_can_extend_the_imported_content_without_replacing_other_rooms() {
    let original = assets();
    let content = Content {
        rooms: extend(original.rooms),
        ..original
    };
    let expected = digest(&content);
    let wire = cache::encode(expected, &content).unwrap();
    let decoded = cache::decode(expected, &wire).unwrap();
    assert!(decoded.eq(&content), "extended content changed on load");
    let selected = decoded.rooms.starts.named(NamedStart::Elsewhere).unwrap();
    assert_eq!(selected.room, Some(SOURCE));
    assert_eq!(selected.doorway, Some(ENTRY));
    assert_eq!(decoded.rooms.actors.species(ACTOR), Some(&actor().value));
}

fn extend(rooms: Rooms) -> Rooms {
    let extra = authored(
        &rooms,
        Vec::from([PopulationEntry {
            family: ActorFamily::Other {
                species: actor_species(),
                parameters: [0, 0],
            },
            place: Pair {
                x: core::num::Wrapping(64),
                y: core::num::Wrapping(96),
            },
        }]),
    );
    Rooms {
        world: extended_world(&rooms.world, extra),
        starts: extended_starts(&rooms.starts),
        tilesets: data::assets::tilesets::Tilesets {
            sets: with_row(&rooms.tilesets.sets, art(&rooms)),
            ..rooms.tilesets
        },
        actors: data::assets::actors::Actors {
            species: with_row(&rooms.actors.species, actor()),
            ..rooms.actors
        },
        ..rooms
    }
}

fn extended_world(world: &World, extra: RoomRow) -> World {
    World::with_enemy_sheets(
        world.rooms().cloned().chain([extra]).collect(),
        world
            .doorways()
            .cloned()
            .chain([doorway(ENTRY, SOURCE, Heading::Right)])
            .collect(),
        world.enemy_sheets().clone(),
    )
    .unwrap()
}

fn extended_starts(starts: &Starts) -> Starts {
    let place = Row {
        key: START,
        value: start(SOURCE, ENTRY),
    };
    Starts::new(
        with_row(starts.places(), place),
        Names {
            elsewhere: Some(START),
            ..starts.names()
        },
    )
    .unwrap()
}

#[test]
#[ignore = "player ROM supplies the unrelated assets"]
fn a_named_start_keeps_its_entry_doorway() {
    let content = fixture(assets());
    let loader = super::loader(&content.rooms).unwrap();
    let named = loader.named_starts[NamedStart::StationStart].unwrap();
    let place = loader
        .rooms
        .get(&named.room)
        .unwrap()
        .start_place(named.place)
        .unwrap();
    assert_eq!(place.doorway, Some(ENTRY));
}

#[test]
#[ignore = "player ROM supplies the unrelated assets"]
fn authored_passage_resolves_a_room_and_preserves_the_target_doorway() {
    let original = fixture(assets());
    let target = rooms::loader::RoomId(919);
    let target_door = types::DoorwayId(201);
    let source = original.rooms.world.rooms().next().unwrap().clone();
    let other = RoomRow {
        key: target,
        value: source.value.clone(),
    };
    let exit = exit_to(
        ENTRY,
        target,
        Destination::Room {
            room: target,
            doorway: target_door,
        },
    );
    let entrance = target_entrance(target_door, target);
    let world = World::new(Vec::from([source, other]), Vec::from([exit, entrance])).unwrap();
    let content = with_starts(
        with_world(original, world),
        starts(start(target, target_door)),
    );
    let expected = digest(&content);
    let wire = cache::encode(expected, &content).unwrap();
    let decoded = cache::decode(expected, &wire).unwrap();
    let placed = super::load_through(&decoded.rooms, &decoded.looks.door_program, ENTRY).unwrap();
    assert_eq!(placed.id, target);
    assert_eq!(placed.entered_through, Some(target_door));
    let arrival = super::room_loading::arrival(&decoded.rooms.world, ENTRY).unwrap();
    assert_eq!(arrival.way, Heading::Left);
    assert_eq!(arrival.view.x, ScreenCoordinate(1).pixels());
}

#[test]
#[ignore = "player ROM supplies the unrelated assets"]
fn an_authored_outside_exit_loads_and_stops_passage() {
    let original = fixture(assets());
    let exit_key = types::DoorwayId(201);
    let destination = Destination::Outside {
        room: rooms::loader::RoomId(919),
        doorway: types::DoorwayId(202),
    };
    let world = outside_exit_world(&original.rooms.world, exit_key, destination);
    let content = with_world(original, world);
    let expected = digest(&content);
    let wire = cache::encode(expected, &content).unwrap();
    let decoded = cache::decode(expected, &wire).unwrap();
    assert_eq!(
        decoded.rooms.world.doorway(exit_key).unwrap().destination,
        destination
    );
    assert_eq!(
        super::load_through(&decoded.rooms, &decoded.looks.door_program, exit_key).err(),
        Some(game::production::played::Fault::RoomLoad(
            rooms::RoomLoadRefusal::UnknownRoom
        ))
    );
}

fn outside_exit_world(
    world: &World,
    exit_key: types::DoorwayId,
    destination: Destination,
) -> World {
    let source = world.rooms().next().unwrap().clone();
    let exit = exit_to(exit_key, SOURCE, destination);
    let extended = RoomRow {
        value: Room {
            doors: source
                .value
                .doors
                .into_iter()
                .chain([placed_door(exit_key)])
                .collect(),
            ..source.value
        },
        ..source
    };
    World::new(
        Vec::from([extended]),
        Vec::from([doorway(ENTRY, SOURCE, Heading::Right), exit]),
    )
    .unwrap()
}

fn exit_to(
    key: types::DoorwayId,
    room: rooms::loader::RoomId,
    destination: Destination,
) -> data::assets::world::DoorwayRow {
    let door = doorway(key, room, Heading::Right);
    data::assets::world::DoorwayRow {
        value: data::assets::world::Doorway {
            destination,
            ..door.value
        },
        ..door
    }
}

fn target_entrance(id: types::DoorwayId, room: rooms::loader::RoomId) -> world::DoorwayRow {
    let door = doorway(id, room, Heading::Left);
    world::DoorwayRow {
        value: world::Doorway {
            arrival: world::Arrival {
                view: world::Pair {
                    x: ScreenCoordinate(1),
                    ..door.value.arrival.view
                },
                ..door.value.arrival
            },
            ..door.value
        },
        ..door
    }
}
