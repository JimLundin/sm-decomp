use super::{ENTRY, SOURCE, assets, authored_room, doorway, load};
use data::assets::actors::{EnemyGraphics, Species, SpriteSet};
use data::assets::art::RowColours;
use data::assets::start::{Names, StartKey, StartPlace, Starts};
use data::assets::world::{ActorFamily, Door, PlacedDoor, PopulationEntry, RoomRow, World};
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

fn start(room: rooms::loader::RoomId, door: types::DoorwayId) -> StartPlace {
    StartPlace {
        room: Some(room),
        doorway: Some(door),
        view: Pair { x: 0, y: 0 },
        samus: Pair { x: 128, y: 72 },
    }
}

fn authored(rooms: &Rooms) -> RoomRow {
    let mut room = authored_room(rooms, 16, 16);
    room.default.tileset = ART;
    room.doors.push(PlacedDoor {
        exit: Door::To(ENTRY),
        footprint: Vec::new(),
    });
    room.default.enemies.push(EnemyGraphics {
        species: ACTOR,
        row: SpriteSet::of::<2>(),
    });
    RoomRow {
        key: SOURCE,
        value: room,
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

fn fixture(mut content: Content) -> Content {
    let rooms = &mut content.rooms;
    let row = authored(rooms);
    rooms.tilesets.sets = Table::new(vec![art(rooms)]).unwrap();
    rooms.world = World::new(vec![row], vec![doorway(ENTRY, SOURCE, Heading::Right)]).unwrap();
    rooms.actors.species = Table::new(vec![actor()]).unwrap();
    rooms.starts = starts(start(SOURCE, ENTRY));
    content
}

fn starts(place: StartPlace) -> Starts {
    let places = Table::new(vec![Row {
        key: START,
        value: place,
    }])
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
    assert!(restored == content, "authored content changed on load");
    let live = Production::load(expected, &encoded).unwrap();
    let plans = &live.station().unwrap().content().loader;
    assert_eq!(
        plans.named_starts[NamedStart::StationStart].unwrap().room,
        SOURCE
    );
    assert_eq!(plans.doorways.get(&ENTRY).unwrap().room, SOURCE);
    assert!(plans.tilesets.contains_key(&ART));
    assert_eq!(
        plans.species.get(&actors::Species(ACTOR.0)),
        Some(&RowColours::BLACK.seen())
    );
    let placed = load(&restored.rooms, &restored.looks.door_program).unwrap();
    assert_eq!(placed.id, SOURCE);
    assert_eq!(placed.tileset, Some(ART));
    let snapshot = live.save().unwrap();
    assert!(live.restore_from(&snapshot).is_ok());
    let cartridge = Production::load(content_cache::CARTRIDGE, &pinned).unwrap();
    assert_eq!(
        cartridge.restore_from(&snapshot).err(),
        Some(AdmissionFault::ContentChanged)
    );
}

fn reject(content: &Content, expected: InvalidContent) {
    let payload = canonical::try_to_bytes(content).unwrap().into_vec();
    let digest = ContentDigest::of(&payload);
    let wire = canonical::try_to_bytes(&(*b"SMCACHE1", payload)).unwrap();
    assert_eq!(
        cache::decode(digest, &wire).err(),
        Some(Fault::Content(expected))
    );
}

#[test]
#[ignore = "player ROM supplies the unrelated assets"]
fn an_authored_reference_must_resolve_even_under_its_own_digest() {
    let mut content = fixture(assets());
    let missing = start(rooms::loader::RoomId(910), ENTRY);
    content.rooms.starts = starts(missing);
    reject(
        &content,
        InvalidContent::NamedStart(NamedStart::StationStart),
    );
    content.rooms.starts = starts(start(SOURCE, types::DoorwayId(910)));
    reject(&content, InvalidContent::Start(START));
    content.rooms.starts = starts(start(SOURCE, ENTRY));
    content.rooms.actors.species = Table::default();
    reject(&content, InvalidContent::Species(ACTOR));
    content.rooms.actors.species = Table::new(vec![actor()]).unwrap();
    content.rooms.tilesets.sets = Table::default();
    reject(&content, InvalidContent::Tileset(ART));
}

#[test]
#[ignore = "player ROM supplies the unrelated assets"]
fn a_start_doorway_must_enter_the_supplied_room() {
    let mut content = fixture(assets());
    let other = rooms::loader::RoomId(919);
    let source = content.rooms.world.rooms().next().unwrap().clone();
    let target = RoomRow {
        key: other,
        value: source.value.clone(),
    };
    let door = doorway(ENTRY, other, Heading::Right);
    content.rooms.world = World::new(vec![source, target], vec![door]).unwrap();
    reject(&content, InvalidContent::Start(START));
}

fn with_row<K: Copy + Ord, V: Clone>(table: &Table<K, V>, row: Row<K, V>) -> Table<K, V> {
    Table::new(table.iter().cloned().chain([row]).collect()).unwrap()
}

#[test]
#[ignore = "player ROM supplies the original rows"]
fn new_keys_can_extend_the_imported_content_without_replacing_other_rooms() {
    let mut content = assets();
    extend(&mut content.rooms);
    let expected = digest(&content);
    let wire = cache::encode(expected, &content).unwrap();
    let decoded = cache::decode(expected, &wire).unwrap();
    assert!(decoded == content, "extended content changed on load");
    let selected = decoded.rooms.starts.named(NamedStart::Elsewhere).unwrap();
    assert_eq!(selected.room, Some(SOURCE));
    assert_eq!(selected.doorway, Some(ENTRY));
    assert_eq!(decoded.rooms.actors.species(ACTOR), Some(&actor().value));
}

fn extend(rooms: &mut Rooms) {
    let mut extra = authored(rooms);
    let room = &mut extra.value;
    room.default.population.push(PopulationEntry {
        family: ActorFamily::Other {
            species: actors::Species(ACTOR.0),
            parameters: [0, 0],
        },
        place: Pair {
            x: core::num::Wrapping(64),
            y: core::num::Wrapping(96),
        },
    });

    rooms.world = World::with_enemy_sheets(
        rooms.world.rooms().cloned().chain([extra]).collect(),
        rooms
            .world
            .doorways()
            .cloned()
            .chain([doorway(ENTRY, SOURCE, Heading::Right)])
            .collect(),
        rooms.world.enemy_sheets().clone(),
    )
    .unwrap();
    let place = Row {
        key: START,
        value: start(SOURCE, ENTRY),
    };
    let places = with_row(rooms.starts.places(), place);
    rooms.starts = Starts::new(
        places,
        Names {
            elsewhere: Some(START),
            ..rooms.starts.names()
        },
    )
    .unwrap();
    rooms.tilesets.sets = with_row(&rooms.tilesets.sets, art(rooms));
    rooms.actors.species = with_row(&rooms.actors.species, actor());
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
    let mut content = fixture(assets());
    let target = rooms::loader::RoomId(919);
    let target_door = types::DoorwayId(201);
    let source = content.rooms.world.rooms().next().unwrap().clone();
    let other = RoomRow {
        key: target,
        value: source.value.clone(),
    };
    let mut exit = doorway(ENTRY, target, Heading::Right);
    exit.value.destination = data::assets::world::Destination::Room {
        room: target,
        doorway: target_door,
    };
    let entrance = doorway(target_door, target, Heading::Right);
    content.rooms.world = World::new(vec![source, other], vec![exit, entrance]).unwrap();
    content.rooms.starts = starts(start(target, target_door));
    let expected = digest(&content);
    let wire = cache::encode(expected, &content).unwrap();
    let decoded = cache::decode(expected, &wire).unwrap();
    let placed = super::load_through(&decoded.rooms, &decoded.looks.door_program, ENTRY).unwrap();
    assert_eq!(placed.id, target);
    assert_eq!(placed.entered_through, Some(target_door));
}

#[test]
#[ignore = "player ROM supplies the unrelated assets"]
fn an_authored_outside_exit_loads_and_stops_passage() {
    let mut content = fixture(assets());
    let mut source = content.rooms.world.rooms().next().unwrap().clone();
    let mut exit = doorway(types::DoorwayId(201), SOURCE, Heading::Right);
    exit.value.destination = data::assets::world::Destination::Outside {
        room: rooms::loader::RoomId(919),
        doorway: types::DoorwayId(202),
    };
    let exit_key = exit.key;
    let destination = exit.value.destination;
    source.value.doors.push(PlacedDoor {
        exit: Door::To(exit.key),
        footprint: Vec::new(),
    });
    content.rooms.world = World::new(
        vec![source],
        vec![doorway(ENTRY, SOURCE, Heading::Right), exit],
    )
    .unwrap();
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
