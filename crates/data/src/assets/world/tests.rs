use super::*;

fn room(id: RoomId) -> Room {
    let version = || Version {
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
        ceres_doors: Vec::new(),
        ceres_ridley: false,
        ceres_vents: Vec::new(),
        setup: RoomSetup::Nothing,
    };
    Room {
        id,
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
        doors: vec![Door::Nowhere, Door::To(doorways::ELEVATOR_TO_FALLING_TILE)],
        conditional: vec![Conditional {
            condition: Condition::PowerBombs,
            version: version(),
        }],
        default: version(),
    }
}

#[test]
fn a_room_lists_its_conditional_versions_then_its_default() {
    let room = room(rooms::CERES_RIDLEY_ROOM);
    let is = |place: usize, version: &Version| {
        room.version(place)
            .is_some_and(|found| core::ptr::eq(found, version))
    };
    assert!(is(0, &room.conditional[0].version));
    assert!(is(1, &room.default));
    assert_eq!(room.version(2), None);
}

const INTO_FALLING_TILE: Doorway = Doorway {
    id: doorways::ELEVATOR_TO_FALLING_TILE,
    room: rooms::FALLING_TILE_ROOM,
    arrival: Arrival {
        way: Heading::Right,
        view: Pair {
            x: ScreenCoordinate(2),
            y: ScreenCoordinate(3),
        },
        speed: None,
    },
    rule: DoorRule::Nothing,
};

#[test]
fn destination_lighting_is_independent_of_source_and_import_order() {
    for source_policy in [ItemLighting::Lit, ItemLighting::Dark] {
        for destination_policy in [ItemLighting::Lit, ItemLighting::Dark] {
            let mut source = room(rooms::CERES_ELEVATOR_ROOM);
            source.item_lighting = source_policy;
            let mut destination = room(rooms::FALLING_TILE_ROOM);
            destination.item_lighting = destination_policy;
            for records in [
                vec![source.clone(), destination.clone()],
                vec![destination.clone(), source.clone()],
            ] {
                let world = World::new(records, vec![INTO_FALLING_TILE]).unwrap();
                let leaving = world.room(source.id).unwrap();
                let arriving = world
                    .room(world.leads_to(leaving.doors[1]).unwrap())
                    .unwrap();
                assert_eq!(leaving.item_lighting, source_policy);
                assert_eq!(arriving.item_lighting, destination_policy);
            }
        }
    }
}

#[test]
fn a_world_holds_each_room_once_by_its_id() {
    let ceres = [rooms::CERES_ELEVATOR_ROOM, rooms::FALLING_TILE_ROOM];
    let world = World::new(ceres.map(room).to_vec(), vec![INTO_FALLING_TILE]).unwrap();
    assert_eq!(
        world.room(rooms::FALLING_TILE_ROOM).map(|room| room.id),
        Some(rooms::FALLING_TILE_ROOM)
    );
    assert_eq!(world.room(rooms::MORPH_BALL_ROOM), None);
    assert_eq!(
        World::new(
            vec![room(rooms::MORPH_BALL_ROOM), room(rooms::MORPH_BALL_ROOM)],
            vec![INTO_FALLING_TILE]
        ),
        Err(Inconsistent::RepeatedRoom(rooms::MORPH_BALL_ROOM))
    );
}

#[test]
fn a_door_leads_into_its_doorways_room_and_a_world_holds_every_doorway_once() {
    let world = World::new(vec![room(rooms::MORPH_BALL_ROOM)], vec![INTO_FALLING_TILE]).unwrap();
    let doors = &world.room(rooms::MORPH_BALL_ROOM).unwrap().doors;
    assert_eq!(
        doors
            .iter()
            .map(|&door| world.leads_to(door))
            .collect::<Vec<_>>(),
        [None, Some(rooms::FALLING_TILE_ROOM)]
    );
    assert_eq!(
        World::new(vec![room(rooms::MORPH_BALL_ROOM)], Vec::new()),
        Err(Inconsistent::MissingDoorway(rooms::MORPH_BALL_ROOM))
    );
    assert_eq!(
        World::new(Vec::new(), vec![INTO_FALLING_TILE, INTO_FALLING_TILE]),
        Err(Inconsistent::RepeatedDoorway(INTO_FALLING_TILE.id))
    );
}
