use super::{
    Area, Arrival, Back, Block, BlockKind, Condition, Conditional, Door, DoorCellPlacement,
    DoorRule, Doorway, DoorwayRow, Heading, Inconsistent, ItemLighting, MapPlace, Pair, PlacedDoor,
    PlmPopulation, Room, RoomId, RoomMarkFlag, RoomRow, RoomSetup, ScreenCoordinate, Screens,
    Scrollers, TilesetId, Version, World, doorways, rooms,
};

fn blank_version() -> Version {
    Version {
        music: crate::assets::music::room_music(0, 0).unwrap(),
        level: Vec::new(),
        scrolls: Vec::new(),
        tileset: TilesetId(0),
        back: Back::Level,
        plms: PlmPopulation {
            entries: Vec::new(),
            scroll_changes: Vec::new(),
        },
        enemies: Vec::new(),
        starting_enemy_tiles: Vec::new(),
        door_enemy_tiles: Vec::new(),
        population: Vec::new(),
        setup: RoomSetup::Nothing,
    }
}

fn room(id: RoomId) -> Room {
    Room {
        name: format!("room {}", id.0),
        place: MapPlace {
            area: Area::Ceres,
            x: 1,
            y: 2,
        },
        size: Screens {
            width: 1,
            height: 1,
        },
        scrollers: Scrollers {
            up: 0x70,
            down: 0xa0,
        },
        item_lighting: ItemLighting::Lit,
        doors: [Door::Nowhere, Door::To(doorways::elevator::TO_FALLING_TILE)]
            .map(|exit| PlacedDoor {
                exit,
                footprint: Vec::new(),
            })
            .to_vec(),
        conditional: Vec::from([Conditional {
            condition: Condition::PowerBombs,
            version: blank_version(),
        }]),
        default: blank_version(),
    }
}

#[test]
fn a_room_lists_its_conditional_versions_then_its_default() {
    let room = room(rooms::CERES_RIDLEY_ROOM);
    let conditional = room.conditional.first().expect("a conditional version");
    assert_eq!(
        room.version(0).map(core::ptr::from_ref),
        Some(core::ptr::from_ref(&conditional.version))
    );
    assert_eq!(
        room.version(1).map(core::ptr::from_ref),
        Some(core::ptr::from_ref(&room.default))
    );
    assert_eq!(room.version(2), None);
}

#[test]
fn typed_conditional_choice_stays_absent_at_the_default_ordinal() {
    let empty = Room {
        conditional: Vec::new(),
        ..room(rooms::CERES_RIDLEY_ROOM)
    };
    let base = room(rooms::CERES_RIDLEY_ROOM);
    let populated = Room {
        default: Version {
            tileset: TilesetId(7),
            ..base.default.clone()
        },
        ..base
    };
    for room in [&empty, &populated] {
        assert_typed_choice(room);
    }
}

fn tileset(version: &Version) -> TilesetId {
    version.tileset
}

fn assert_typed_choice(room: &Room) {
    use session::progress;

    let index = room.conditional.len();
    let default = Some(room.default.tileset);
    let first = room
        .conditional
        .first()
        .map(|entry| tileset(&entry.version));

    assert_eq!(
        room.selected(progress::Version::Conditional(index))
            .map(tileset),
        None
    );
    assert_eq!(
        room.selected(progress::Version::Default).map(tileset),
        default
    );
    assert_eq!(room.version(index).map(tileset), default);
    assert_eq!(
        room.selected(progress::Version::Conditional(0))
            .map(tileset),
        first
    );
}

fn row(key: RoomId) -> RoomRow {
    RoomRow {
        key,
        value: room(key),
    }
}

fn source_row(value: Room) -> RoomRow {
    RoomRow {
        key: rooms::MORPH_BALL_ROOM,
        value,
    }
}

fn single_room(value: Room) -> Result<World, Inconsistent> {
    World::new(Vec::from([source_row(value)]), Vec::from([outside()]))
}

const INTO_FALLING_TILE: DoorwayRow = DoorwayRow {
    key: doorways::elevator::TO_FALLING_TILE,
    value: Doorway {
        escape_route: super::EscapeRoute::Elsewhere,
        destination: super::Destination::Room {
            room: rooms::FALLING_TILE_ROOM,
            doorway: doorways::elevator::TO_FALLING_TILE,
        },
        arrival: Arrival {
            way: Heading::Right,
            view: Pair {
                x: ScreenCoordinate(2),
                y: ScreenCoordinate(3),
            },
            speed: None,
            spawn: None,
        },
        rule: DoorRule::Nothing,
    },
};

#[test]
fn destination_lighting_is_independent_of_source_and_import_order() {
    for source_policy in [ItemLighting::Lit, ItemLighting::Dark] {
        for destination_policy in [ItemLighting::Lit, ItemLighting::Dark] {
            let source = Room {
                item_lighting: source_policy,
                ..room(rooms::CERES_ELEVATOR_ROOM)
            };
            let destination = Room {
                item_lighting: destination_policy,
                ..room(rooms::FALLING_TILE_ROOM)
            };
            assert_destination_lighting(&source, &destination);
        }
    }
}

fn assert_destination_lighting(from: &Room, into: &Room) {
    let source = RoomRow {
        key: rooms::CERES_ELEVATOR_ROOM,
        value: from.clone(),
    };
    let destination = RoomRow {
        key: rooms::FALLING_TILE_ROOM,
        value: into.clone(),
    };
    for records in [
        Vec::from([source.clone(), destination.clone()]),
        Vec::from([destination.clone(), source.clone()]),
    ] {
        let world = World::new(records, Vec::from([INTO_FALLING_TILE])).unwrap();
        let leaving = world.room(source.key).unwrap();
        let arriving = world
            .room(
                world
                    .leads_to(leaving.doors.get(1).expect("a second door").exit)
                    .unwrap(),
            )
            .unwrap();
        assert_eq!(leaving.item_lighting, source.value.item_lighting);
        assert_eq!(arriving.item_lighting, destination.value.item_lighting);
    }
}

#[test]
fn a_world_holds_each_room_once_by_its_id() {
    let ceres = [rooms::CERES_ELEVATOR_ROOM, rooms::FALLING_TILE_ROOM];
    let world = World::new(ceres.map(row).to_vec(), Vec::from([INTO_FALLING_TILE])).unwrap();
    assert_eq!(
        world.room(rooms::FALLING_TILE_ROOM),
        Some(&room(rooms::FALLING_TILE_ROOM))
    );
    assert_eq!(world.room(rooms::MORPH_BALL_ROOM), None);
    assert_eq!(
        World::new(
            Vec::from([row(rooms::MORPH_BALL_ROOM), row(rooms::MORPH_BALL_ROOM)]),
            Vec::from([INTO_FALLING_TILE])
        ),
        Err(Inconsistent::Keys(types::keyed::TableError::DuplicateKey))
    );
}

#[test]
fn a_door_leads_into_its_doorways_room_and_a_world_holds_every_doorway_once() {
    let world = World::new(
        Vec::from([row(rooms::MORPH_BALL_ROOM), row(rooms::FALLING_TILE_ROOM)]),
        Vec::from([INTO_FALLING_TILE]),
    )
    .unwrap();
    let doors = &world.room(rooms::MORPH_BALL_ROOM).unwrap().doors;
    assert_eq!(
        doors
            .iter()
            .map(|door| world.leads_to(door.exit))
            .collect::<Vec<_>>(),
        [None, Some(rooms::FALLING_TILE_ROOM)]
    );
    assert_eq!(
        World::new(Vec::from([row(rooms::MORPH_BALL_ROOM)]), Vec::new()),
        Err(Inconsistent::MissingDoorway(rooms::MORPH_BALL_ROOM))
    );
    assert_eq!(
        World::new(
            Vec::new(),
            Vec::from([INTO_FALLING_TILE, INTO_FALLING_TILE])
        ),
        Err(Inconsistent::Keys(types::keyed::TableError::DuplicateKey))
    );
}

fn blank_level_room(id: RoomId) -> Room {
    let blank = room(id);
    let level = Vec::from_iter(std::iter::repeat_n(Block::default(), blank.size.blocks()));
    let conditional = blank
        .conditional
        .first()
        .expect("a conditional version")
        .clone();
    Room {
        conditional: Vec::from([Conditional {
            version: Version {
                level: level.clone(),
                ..conditional.version.clone()
            },
            ..conditional
        }]),
        default: Version {
            level,
            ..blank.default.clone()
        },
        ..blank
    }
}

fn without_door_mark(source: &Room) -> Room {
    let unmarked = source
        .default
        .level
        .iter()
        .enumerate()
        .map(|(place, &block)| beside_door(place, block))
        .collect();
    Room {
        default: Version {
            level: unmarked,
            ..source.default.clone()
        },
        ..source.clone()
    }
}

#[test]
fn world_blocks_keeps_a_door_mark_past_the_list_for_solid_motion() {
    let mut source = blank_level_room(rooms::MORPH_BALL_ROOM);
    let past = BlockKind::new(9, u8::try_from(source.doors.len()).unwrap());
    let first = source.default.level.first_mut().unwrap();
    *first = Block {
        kind: past,
        ..*first
    };
    let world = single_room(source).unwrap();
    let room = world.room(rooms::MORPH_BALL_ROOM).unwrap();
    let loaded = room.level(room.conditional.len()).unwrap();
    assert_eq!(loaded.first().unwrap().kind, past);
}

#[test]
fn doors_can_share_cells_across_versions_but_footprints_cannot_overlap() {
    let mut source = blank_level_room(rooms::MORPH_BALL_ROOM);
    let at = DoorCellPlacement {
        version: 0,
        cell: types::Cell { x: 0, y: 0 },
        flag: RoomMarkFlag::Set,
    };
    let [first_door, second_door] = source.doors.first_chunk_mut().expect("two doors");
    first_door.footprint.push(at);
    second_door
        .footprint
        .push(DoorCellPlacement { version: 1, ..at });
    let conditional_level = source.level(0).unwrap();
    let default_level = source.level(1).unwrap();
    let first = conditional_level.first().expect("a conditional door cell");
    let second = default_level.first().expect("a default door cell");
    assert_eq!(first.kind, BlockKind::new(9, 128));
    assert_eq!(second.kind, BlockKind::new(9, 129));
    assert_eq!(
        single_room(source.clone()).err(),
        None,
        "the world must be accepted"
    );
    assert_footprint_refusals(&source, at);
}

fn assert_footprint_refusals(source: &Room, at: DoorCellPlacement) {
    let refused = Err(Inconsistent::DoorFootprint(rooms::MORPH_BALL_ROOM));
    assert_eq!(single_room(without_door_mark(source)), refused);
    for malformed in [
        at,
        DoorCellPlacement { version: 2, ..at },
        DoorCellPlacement {
            cell: types::Cell { x: 16, y: 0 },
            ..at
        },
    ] {
        let mut modified = source.clone();
        let other_door = modified.doors.get_mut(1).expect("second door");
        other_door.footprint.push(malformed);
        assert_eq!(single_room(modified), refused);
    }
}

fn beside_door(place: usize, block: Block) -> Block {
    if place == 1 {
        Block {
            kind: BlockKind::new(9, 0),
            ..block
        }
    } else {
        block
    }
}

#[test]
fn door_lists_admit_every_word_key_and_refuse_the_next() {
    let door = PlacedDoor {
        exit: Door::Nowhere,
        footprint: Vec::new(),
    };
    let mut source = Room {
        doors: Vec::from_iter(std::iter::repeat_n(door, usize::from(u16::MAX) + 1)),
        ..room(rooms::MORPH_BALL_ROOM)
    };
    assert_eq!(
        World::new(Vec::from([source_row(source.clone())]), Vec::new()).err(),
        None,
        "the world must be accepted"
    );
    let extra = source.doors.first().expect("a full door list").clone();
    source.doors.push(extra);
    let id = rooms::MORPH_BALL_ROOM;
    assert_eq!(
        World::new(Vec::from([source_row(source)]), Vec::new()),
        Err(Inconsistent::DoorCapacity(id))
    );
}

fn outside() -> DoorwayRow {
    with_destination(super::Destination::Outside {
        room: rooms::FALLING_TILE_ROOM,
        doorway: INTO_FALLING_TILE.key,
    })
}

#[test]
fn dangling_room_destinations_are_refused_at_construction_and_decode() {
    let rooms = Vec::from([row(rooms::MORPH_BALL_ROOM)]);
    let missing_room = INTO_FALLING_TILE;
    let missing_doorway = with_destination(super::Destination::Room {
        room: rooms::MORPH_BALL_ROOM,
        doorway: types::DoorwayId(u16::MAX),
    });
    for door in [missing_room, missing_doorway] {
        let doorways = Vec::from([door]);
        assert_eq!(
            World::new(rooms.clone(), doorways.clone()),
            Err(Inconsistent::MissingDestination(INTO_FALLING_TILE.key))
        );
        refuses_wire(&rooms, &doorways);
    }
}

#[test]
fn outside_destinations_cannot_name_loaded_rooms() {
    let rooms = Vec::from([row(rooms::FALLING_TILE_ROOM)]);
    let doorways = Vec::from([outside()]);
    assert_eq!(
        World::new(rooms.clone(), doorways.clone()),
        Err(Inconsistent::ConflictingRoom(rooms::FALLING_TILE_ROOM))
    );
    refuses_wire(&rooms, &doorways);
}

fn with_destination(destination: super::Destination) -> DoorwayRow {
    DoorwayRow {
        value: Doorway {
            destination,
            ..INTO_FALLING_TILE.value
        },
        ..INTO_FALLING_TILE
    }
}

#[derive(serde::Serialize)]
struct UncheckedWorld<'a> {
    rooms: &'a [RoomRow],
    doorways: &'a [DoorwayRow],
    enemy_sheets: super::EnemySheets,
}

fn refuses_wire(rooms: &[RoomRow], doorways: &[DoorwayRow]) {
    let wire = canonical::try_to_bytes(&UncheckedWorld {
        rooms,
        doorways,
        enemy_sheets: super::EnemySheets::new(),
    })
    .unwrap();
    assert_eq!(
        canonical::from_bytes::<World>(&wire),
        Err(canonical::DecodeError::Refused)
    );
}

#[test]
fn mismatched_destination_room_is_refused_at_construction_and_decode() {
    let rooms = vec![row(rooms::MORPH_BALL_ROOM), row(rooms::FALLING_TILE_ROOM)];
    let mut exit = INTO_FALLING_TILE;
    exit.key = types::DoorwayId(u16::MAX);
    exit.value.destination = super::Destination::Room {
        room: rooms::MORPH_BALL_ROOM,
        doorway: INTO_FALLING_TILE.key,
    };
    let exit_key = exit.key;
    let doorways = vec![INTO_FALLING_TILE, exit];
    let wire = canonical::try_to_bytes(&(&rooms, &doorways, super::EnemySheets::new())).unwrap();
    let constructed = World::new(rooms, doorways).err();
    let decoded = canonical::from_bytes::<World>(&wire).err();
    assert_eq!(
        (constructed, decoded),
        (
            Some(Inconsistent::MissingDestination(exit_key)),
            Some(canonical::DecodeError::Refused),
        )
    );
}
