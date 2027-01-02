use super::room_name;
use super::{
    Arrival, BTreeMap, Back, BossBits, CERES_ELEVATOR, CERES_ELEVATOR_ROOM, CERES_RIDLEY_ROOM,
    Conditional, DEAD_SCIENTIST_ROOM, DOOR_BANK, DOORWAYS, DoorRule, Doorway, DoorwayId,
    ESCAPE_ROOM_58, EnemySheets, FALLING_TILE_ROOM, GREEN_HILL_ZONE, Heading, ImportedWorld, Lorom,
    MAGNET_STAIRS_ROOM, MORPH_BALL_ROOM, MapPlace, NamedRoom, NativeLocation, PLACES, Pair,
    ROOM_BANK, Reader, Refused, RomAddress, Room, RoomId, RoomSetup, RoomState, ScreenCoordinate,
    Screens, TILESETS, TilesetIndex, Version, VersionSource, Why, World, arrival,
    check_mounted_vents, condition, decode, door_rule, doorway, elevator, falling_tile,
    from_decoded, has_mounted_vents, id, import, item_lighting, key, native_room, room,
    room_refusal, tileset_index, version, version_places, world,
};
use crate::rom::{TestPatch, blank_image, patched_image};
use data::assets::actors::{EnemyTileSource, MORPH_BALL_EYE};
use data::assets::art::TileSheet;
use data::assets::tilesets;
use data::assets::world::{BossKind, Event, Set};

#[test]
fn every_registered_room_has_one_place() {
    for room in PLACES.iter().map(|entry| entry.id) {
        let label = room_name(room).unwrap();
        assert_eq!(key(room).and_then(id), Some(room), "{label}");
    }
    for (place, entry) in PLACES.iter().enumerate() {
        assert_eq!(
            PLACES
                .iter()
                .take(place)
                .position(|previous| previous.address == entry.address),
            None
        );
    }
}

#[test]
fn every_registered_doorway_and_tileset_has_one_place() {
    for id in DOORWAYS.iter().map(|entry| entry.id) {
        let label = "registered doorway";
        let places = Vec::from_iter(DOORWAYS.iter().filter(|entry| entry.id == id));
        assert_eq!(places.len(), 1, "{label}");
        assert_eq!(
            doorway(RomAddress::new(
                DOOR_BANK,
                places.first().expect(label).address
            )),
            Some(id)
        );
    }

    for id in crate::tileset::TILESETS {
        let index = tileset_index(id);
        assert_ne!(index, None, "{id:?}");
        assert_eq!(
            TILESETS
                .iter()
                .filter(|entry| Some(entry.address) == index)
                .count(),
            1
        );
    }
    assert_eq!(TILESETS.len(), crate::tileset::TILESETS.len());
}

#[test]
fn an_unregistered_room_is_refused() {
    let unregistered = RoomId(10);
    assert_eq!(
        import(Lorom::new(&[]), &[unregistered]),
        Err(room_refusal(unregistered, "registry", Why::Unknown))
    );
}

#[test]
fn arrival_names_each_way_and_keeps_screen_coordinates_and_fractional_speed() {
    let at = RomAddress::new(0x80, 0x8000);
    for (direction, way) in [
        (0, Heading::Right),
        (1, Heading::Left),
        (2, Heading::Down),
        (3, Heading::Up),
    ] {
        for cap in [0, 4] {
            let header = [0, 0, 0, direction | cap, 0, 0, 7, 13, 0x45, 0x23];
            let found = arrival(Reader::new(Lorom::new(&header), "test arrival"), at).unwrap();
            assert_eq!(found.way, way);
            assert_eq!(found.view.x.pixels().0, 7 * 256);
            assert_eq!(found.view.y.pixels().0, 13 * 256);
            assert_eq!(found.speed, Some(core::num::Wrapping(0x0023_4500)));
        }
    }
}

#[test]
fn arrival_distinguishes_zero_speed_from_the_passages_default() {
    let at = RomAddress::new(0x80, 0x8000);
    for (speed, expected) in [
        (0_i16, Some(0)),
        (i16::MAX, Some(0x007f_ff00)),
        (-1, None),
        (i16::MIN, None),
    ] {
        let [low, high] = speed.to_le_bytes();
        let header = [0, 0, 0, 3, 0, 0, 0xff, 0, low, high];
        let found = arrival(Reader::new(Lorom::new(&header), "test arrival"), at).unwrap();
        assert_eq!(found.speed.map(|value| value.0), expected);
        assert_eq!(found.view.x.pixels().0, 0xff00);
        assert_eq!(found.view.y.pixels().0, 0);
    }
}

#[test]
fn a_partial_arrival_record_is_refused() {
    let at = RomAddress::new(0x80, 0x8000);
    for length in 0..10 {
        assert_eq!(
            arrival(
                Reader::new(
                    Lorom::new([0; 10].get(..length).expect("a prefix")),
                    "test arrival"
                ),
                at
            ),
            Err(Refused::new("test arrival", Why::Outside))
        );
    }
}

#[test]
#[ignore = "requires the player's ROM"]
fn every_loaded_doorway_preserves_its_arrival_content() {
    let cartridge = crate::rom::required_rom();
    let image = cartridge.lorom();
    let world = import(image, &LOADED).unwrap();
    for NativeLocation { id, address } in DOORWAYS {
        let header = image.read(RomAddress::new(DOOR_BANK, address), 10).unwrap();
        let held = world.doorway(id).unwrap().arrival;
        assert_eq!(held.spawn, None, "{id:?}: authored spawn");
        let direction = match held.way {
            Heading::Right => 0,
            Heading::Left => 1,
            Heading::Down => 2,
            Heading::Up => 3,
        };
        let [_, _, _, way, _, _, x, y, speed_low, speed_high]: [u8; 10] =
            header.try_into().unwrap();
        assert!(direction == (way % 4), "{id:?}: way");
        assert!(held.view.x.0 == x, "{id:?}: view.x");
        assert!(held.view.y.0 == y, "{id:?}: view.y");
        let speed = i16::from_le_bytes([speed_low, speed_high]);
        match held.speed {
            Some(current) => assert!(
                i64::from(current.0) == i64::from(speed) * 256,
                "{id:?}: speed"
            ),
            None => assert_eq!(speed.cmp(&0), core::cmp::Ordering::Less, "{id:?}: speed"),
        }
    }
}

const LOADED: [RoomId; 7] = [
    MORPH_BALL_ROOM,
    CERES_ELEVATOR_ROOM,
    FALLING_TILE_ROOM,
    MAGNET_STAIRS_ROOM,
    DEAD_SCIENTIST_ROOM,
    ESCAPE_ROOM_58,
    CERES_RIDLEY_ROOM,
];

fn destination_name(world: &World, exit: world::Door) -> &str {
    let Some(to) = world.leads_to(exit) else {
        return "nowhere";
    };
    room_name(to).unwrap()
}

#[test]
#[ignore = "requires the player's ROM"]
fn a_door_names_the_room_it_leads_to_by_id() {
    let cartridge = crate::rom::required_rom();
    let world = import(cartridge.lorom(), &[MORPH_BALL_ROOM, CERES_RIDLEY_ROOM]).unwrap();
    let leads_to = |id| {
        world
            .room(id)
            .unwrap()
            .doors
            .iter()
            .map(|door| destination_name(&world, door.exit))
            .collect::<std::collections::BinaryHeap<&str>>()
            .into_sorted_vec()
    };
    assert_eq!(
        leads_to(MORPH_BALL_ROOM),
        [
            "Blue Brinstar Elevator Room",
            "Construction Zone",
            "Green Hill Zone",
            "nowhere"
        ]
    );
    assert_eq!(leads_to(CERES_RIDLEY_ROOM), ["58 Escape Room"]);
}

#[test]
#[ignore = "requires the player's ROM"]
fn a_door_to_an_unregistered_room_is_refused() {
    let cartridge = crate::rom::required_rom();
    let error = import(cartridge.lorom(), &[GREEN_HILL_ZONE])
        .map(|world| world.rooms().count())
        .expect_err("a door to an unregistered room is refused");
    assert_eq!(error.why, Why::Unknown);
    assert_ne!(
        error
            .record
            .strip_prefix(&format!("room {} door ", GREEN_HILL_ZONE.0))
            .and_then(|door| door.strip_suffix(" destination")),
        None
    );
}

#[test]
fn a_condition_names_progress_terms_and_refuses_what_has_no_id() {
    let room = CERES_RIDLEY_ROOM;
    let mut main = Set::default();
    main.insert(BossKind::MainBoss);
    assert_eq!(
        condition(room, room::Condition::AreaBossDead),
        Ok(world::Condition::Defeated(main))
    );
    assert_eq!(
        condition(room, room::Condition::BossDead(BossBits(1))),
        Ok(world::Condition::Defeated(main))
    );
    assert_eq!(
        condition(room, room::Condition::Event(Event::PlanetAwake)),
        Ok(world::Condition::Happened(Event::PlanetAwake))
    );
    assert_eq!(
        condition(room, room::Condition::BossDead(BossBits(8))),
        Err(room_refusal(room, "boss condition", Why::Unknown))
    );
    assert_eq!(
        condition(room, room::Condition::Door(RomAddress::new(0x83, 0x8000))),
        Err(room_refusal(room, "doorway condition", Why::Unknown))
    );
    let first = DOORWAYS.first().expect("first registered doorway");
    let through = RomAddress::new(DOOR_BANK, first.address);
    assert_eq!(
        condition(room, room::Condition::Door(through)),
        Ok(world::Condition::EnteredBy(first.id))
    );
}

fn escape_tileset(version: &Version) -> Option<rooms::loader::TilesetId> {
    match version.tileset {
        tilesets::CERES_ESCAPE
        | tilesets::CERES_ELEVATOR_ESCAPE
        | tilesets::CERES_RIDLEY_ESCAPE => Some(version.tileset),
        _ => None,
    }
}

fn assert_door_destinations(world: &World, id: RoomId, room: &Room, decoded: &room::Room) {
    assert_eq!(room.doors.len(), decoded.doors.doors.len(), "{id:?}: doors");
    for (index, ours) in room.doors.iter().enumerate() {
        match (ours.exit, decoded.doors.doors.get(index).copied()) {
            (world::Door::To(through), Some(room::Door::ToRoom(at))) => {
                let into = world.leads_to(ours.exit).unwrap();
                assert_eq!(key(into), Some(at));
                assert_eq!(world.doorway(through).unwrap().destination.room(), into);
            }
            pair => assert_eq!(pair, (world::Door::Nowhere, Some(room::Door::Nowhere))),
        }
    }
}

fn check_conditions(id: RoomId, room: &Room, decoded: &room::Room) {
    assert_eq!(
        room.conditional
            .iter()
            .map(|ours| Ok(ours.condition))
            .collect::<Vec<Result<world::Condition, Refused>>>(),
        decoded
            .conditional
            .iter()
            .map(|theirs| condition(id, theirs.condition))
            .collect::<Vec<Result<world::Condition, Refused>>>()
    );
}

fn check_versions(image: Lorom<'_>, id: RoomId, room: &Room, decoded: &room::Room) {
    let places = version_places(image, id).unwrap();
    assert_eq!(places.len(), room.conditional.len().saturating_add(1));
    let states = decoded.states();
    assert_eq!(states.len(), places.len(), "{id:?}: versions");
    for (place, state) in states.into_iter().enumerate() {
        let held = places.get(place).expect("a held version place");
        let version = room.version(place).unwrap();
        assert!(
            room.level(place).unwrap() == state.layers.layer1,
            "{id:?}: version {place} level"
        );
        assert!(version.plms == state.plms, "{id:?}: version {place} plms");
        assert_eq!(
            version.music,
            data::assets::music::room_music(state.music.data, state.music.track).unwrap(),
        );
        assert_eq!(
            tileset_index(version.tileset),
            Some(TilesetIndex(state.tileset))
        );
        assert_eq!(version.back == Back::Level, state.layers.layer2.is_some());
        assert_eq!(held.state, state.at);
        assert!(
            held.scroll_lists == state.scroll_lists,
            "{id:?}: version {place} scroll lists"
        );
    }
}

#[test]
#[ignore = "requires the player's ROM"]
fn each_room_holds_what_the_decoder_reads() {
    let cartridge = crate::rom::required_rom();
    let ids = LOADED;
    let world = import(cartridge.lorom(), &ids).unwrap();
    for id in ids {
        let decoded = room::decode(cartridge.lorom(), key(id).unwrap()).unwrap();
        let room = world.room(id).unwrap();
        assert_eq!(Some(room.name.as_str()), room_name(id));
        assert_eq!(room.place.area, decoded.area);
        assert_eq!([room.place.x, room.place.y], {
            let place = decoded.map_position;
            [place.x, place.y]
        });
        assert_eq!(room.size, decoded.size);
        assert_eq!(room.scrollers, decoded.scrollers);
        assert_eq!(room.item_lighting, item_lighting(decoded.cre));
        assert_eq!(room.doors.len(), decoded.doors.doors.len());
        assert_door_destinations(&world, id, room, &decoded);
        assert_eq!(room.conditional.len(), decoded.conditional.len());
        check_versions(cartridge.lorom(), id, room, &decoded);
        if room.place.area == data::room::Area::Ceres {
            let first = room.conditional.first().expect("a conditional state");
            assert_ne!(escape_tileset(&first.version), None, "{id:?}");
            assert_eq!(escape_tileset(&room.default), None, "{id:?}");
        }
        check_conditions(id, room, &decoded);
    }
    assert_eq!(
        import(cartridge.lorom(), &[MORPH_BALL_ROOM, MORPH_BALL_ROOM]).err(),
        Some(Refused::new(
            &format!(
                "world {:?}",
                world::Inconsistent::Keys(types::keyed::TableError::DuplicateKey)
            ),
            Why::Layout
        ))
    );
}

#[test]
fn only_the_item_colour_flag_changes_the_imported_lighting_policy() {
    for unrelated in (0..=u8::MAX).filter(|flags| flags & 1 == 0) {
        assert_eq!(item_lighting(unrelated), world::ItemLighting::Lit);
        assert_eq!(item_lighting(unrelated | 1), world::ItemLighting::Dark);
    }
}

#[test]
#[ignore = "requires the player's ROM"]
fn imported_room_lighting_survives_unrelated_header_flags() {
    let cartridge = crate::rom::required_rom();
    let decoded = decode(cartridge.lorom(), CERES_ELEVATOR_ROOM).unwrap();
    let imported = |flags| {
        let room = room::Room {
            cre: flags,
            ..decoded.clone()
        };
        from_decoded(
            cartridge.lorom(),
            NamedRoom {
                configuration: native_room(CERES_ELEVATOR_ROOM).unwrap(),
                name: room_name(CERES_ELEVATOR_ROOM).unwrap(),
            },
            room,
            &mut ImportedWorld {
                doorways: BTreeMap::new(),
                enemy_sheets: EnemySheets::new(),
            },
        )
        .unwrap()
    };
    let lit = imported(0);
    let dark = imported(1);
    assert_eq!(lit.item_lighting, world::ItemLighting::Lit);
    assert_eq!(dark.item_lighting, world::ItemLighting::Dark);
    assert!(imported(0xfe) == lit, "unrelated flags change the lit room");
    assert!(
        imported(0xff) == dark,
        "unrelated flags change the dark room"
    );
    assert!(
        Room {
            item_lighting: world::ItemLighting::Lit,
            ..dark
        } == lit,
        "lighting is not the only difference between the rooms"
    );
}

#[test]
#[ignore = "requires the player's ROM"]
fn every_loaded_version_holds_a_block_for_each_of_its_rooms_and_its_screens_scroll_areas() {
    let cartridge = crate::rom::required_rom();
    let world = import(cartridge.lorom(), &LOADED).unwrap();
    for row in world.rooms() {
        let room = &row.value;
        let versions = room.conditional.iter().map(|entry| &entry.version);
        for version in versions.chain([&room.default]) {
            assert_eq!(version.level.len(), room.size.blocks(), "{:?}", row.key);
            let screens = usize::from(room.size.width) * usize::from(room.size.height);
            assert_eq!(
                version.scrolls.len().max(screens),
                version.scrolls.len(),
                "{:?}",
                row.key
            );
        }
    }
}

#[test]
#[ignore = "requires the player's ROM"]
fn a_version_short_of_blocks_or_scroll_areas_or_with_unknown_setup_code_is_refused() {
    let cartridge = crate::rom::required_rom();
    let id = DEAD_SCIENTIST_ROOM;
    let decoded = room::decode(cartridge.lorom(), key(id).unwrap()).unwrap();
    let import = |cut: VersionCut| {
        version(
            cartridge.lorom(),
            VersionSource {
                room: native_room(id).unwrap(),
                size: decoded.size,
            },
            cut.applied(decoded.default.clone()),
            &mut EnemySheets::new(),
        )
        .map(|version| version.setup)
    };
    assert_eq!(import(VersionCut::Whole), Ok(RoomSetup::CeresHaze));
    assert_eq!(
        import(VersionCut::LastLayer1Block),
        Err(room_refusal(id, "level size", Why::Layout))
    );
    assert_eq!(
        import(VersionCut::ScrollAreas),
        Err(room_refusal(id, "scroll size", Why::Layout))
    );
    assert_eq!(
        import(VersionCut::SetupCode),
        Err(room_refusal(id, "setup", Why::Unknown))
    );
}

#[derive(Clone, Copy)]
enum VersionCut {
    Whole,
    LastLayer1Block,
    ScrollAreas,
    SetupCode,
}

impl VersionCut {
    fn applied(self, mut state: RoomState) -> RoomState {
        match self {
            Self::Whole => state,
            Self::LastLayer1Block => {
                let _ = state.layers.layer1.pop();
                state
            }
            Self::ScrollAreas => RoomState {
                scroll_areas: Vec::new(),
                ..state
            },
            Self::SetupCode => RoomState {
                setup_code: RomAddress::new(ROOM_BANK, 0x8000),
                ..state
            },
        }
    }
}

#[test]
#[ignore = "requires the player's ROM"]
fn each_doorway_names_the_rule_its_door_code_runs() {
    let cartridge = crate::rom::required_rom();
    let world = import(cartridge.lorom(), &LOADED).unwrap();
    for NativeLocation { id, .. } in DOORWAYS {
        let rule = world.doorway(id).map(|doorway| doorway.rule);
        let expected = match id {
            elevator::TO_FALLING_TILE => DoorRule::FromCeresShaft,
            falling_tile::TO_ELEVATOR => DoorRule::ToCeresShaft,
            _ => DoorRule::Nothing,
        };
        assert_eq!(rule, Some(expected), "{id:?}");
    }
    let first = DOORWAYS.first().expect("first registered doorway");
    let header = RomAddress::new(DOOR_BANK, first.address);
    assert_eq!(
        door_rule(Reader::new(cartridge.lorom(), "test door rule"), header),
        Ok(DoorRule::Nothing)
    );
}

fn vented(mount: world::VentMount) -> Version {
    Version {
        music: data::assets::music::room_music(0, 0).unwrap(),
        level: Vec::new(),
        scrolls: Vec::new(),
        tileset: CERES_ELEVATOR,
        back: Back::Level,
        plms: data::plm::PlmPopulation::default(),
        enemies: Vec::new(),
        starting_enemy_tiles: Vec::new(),
        door_enemy_tiles: Vec::new(),
        population: ::std::vec::Vec::from([world::PopulationEntry {
            family: world::ActorFamily::Vent(mount),
            place: Pair {
                x: core::num::Wrapping(0),
                y: core::num::Wrapping(0),
            },
        }]),
        setup: RoomSetup::Nothing,
    }
}

#[derive(Clone, Copy)]
struct ShaftEntrance {
    id: DoorwayId,
    rule: DoorRule,
}

fn shaft(escape: world::VentMount, ways_in: &[ShaftEntrance]) -> World {
    let room = Room {
        name: "shaft".to_owned(),
        place: MapPlace {
            area: data::room::Area::Ceres,
            x: 0,
            y: 0,
        },
        size: Screens {
            width: 0,
            height: 0,
        },
        scrollers: data::room::Scrollers { up: 0, down: 0 },
        item_lighting: world::ItemLighting::Lit,
        doors: Vec::new(),
        conditional: Vec::from([Conditional {
            condition: world::Condition::PowerBombs,
            version: vented(escape),
        }]),
        default: vented(world::VentMount::Facing(world::VentFacing::Up)),
    };
    World::new(
        Vec::from([world::RoomRow {
            key: CERES_ELEVATOR_ROOM,
            value: room,
        }]),
        ways_in.iter().copied().map(shaft_doorway).collect(),
    )
    .unwrap()
}

fn shaft_doorway(ShaftEntrance { id, rule }: ShaftEntrance) -> world::DoorwayRow {
    world::DoorwayRow {
        key: id,
        value: Doorway {
            escape_route: rooms::doors::EscapeRoute::Elsewhere,
            destination: world::Destination::Room {
                room: CERES_ELEVATOR_ROOM,
                doorway: id,
            },
            arrival: Arrival {
                way: Heading::Down,
                view: Pair {
                    x: ScreenCoordinate(0),
                    y: ScreenCoordinate(0),
                },
                speed: None,
                spawn: None,
            },
            rule,
        },
    }
}

fn starts_by(door: Option<DoorwayId>) -> data::assets::start::Starts {
    let key = data::assets::start::StartKey {
        area: data::room::Area::Ceres,
        number: 0,
    };
    data::assets::start::Starts::new(
        types::keyed::Table::new(Vec::from([data::assets::start::PlaceRow {
            key,
            value: data::assets::start::StartPlace {
                room: Some(CERES_ELEVATOR_ROOM),
                doorway: door,
                view: types::Pair { x: 0, y: 0 },
                samus: types::Pair { x: 0x80, y: 0x48 },
            },
        }]))
        .unwrap(),
        data::assets::start::Names {
            station: key,
            landing: key,
            elsewhere: None,
        },
    )
    .unwrap()
}

#[test]
fn a_room_with_mounted_vents_is_entered_only_by_the_shafts_entry_rule() {
    let entry = ShaftEntrance {
        id: falling_tile::TO_ELEVATOR,
        rule: DoorRule::ToCeresShaft,
    };
    let by_rule = shaft(world::VentMount::ShaftLeft, &[entry]);
    assert_eq!(
        check_mounted_vents(&by_rule, &starts_by(Some(falling_tile::TO_ELEVATOR))),
        Ok(())
    );
    let refused = Err(room_refusal(
        CERES_ELEVATOR_ROOM,
        "mounted vent entry",
        Why::Layout,
    ));
    let by_other_door = shaft(
        world::VentMount::ShaftRight,
        &[
            entry,
            ShaftEntrance {
                id: elevator::TO_FALLING_TILE,
                rule: DoorRule::Nothing,
            },
        ],
    );
    assert_eq!(
        check_mounted_vents(&by_other_door, &starts_by(Some(falling_tile::TO_ELEVATOR))),
        refused
    );
    assert_eq!(check_mounted_vents(&by_rule, &starts_by(None)), refused);
    assert_eq!(
        check_mounted_vents(&by_rule, &starts_by(Some(elevator::TO_FALLING_TILE))),
        refused
    );
    assert_eq!(
        check_mounted_vents(&by_rule, &starts_by(Some(DoorwayId(0x1234)))),
        refused
    );
}

#[test]
fn a_room_without_mounted_vents_may_be_entered_any_way() {
    let unmounted = shaft(
        world::VentMount::Facing(world::VentFacing::Left),
        &[ShaftEntrance {
            id: falling_tile::TO_ELEVATOR,
            rule: DoorRule::Nothing,
        }],
    );
    assert_eq!(check_mounted_vents(&unmounted, &starts_by(None)), Ok(()));
}

#[test]
#[ignore = "requires the player's ROM"]
fn the_imported_shafts_escape_holds_mounted_vents_and_every_way_in_runs_its_entry_rule() {
    let cartridge = crate::rom::required_rom();
    let world = import(cartridge.lorom(), &LOADED).unwrap();
    let starts = crate::start::starts(cartridge.lorom()).unwrap();
    let mounted = Vec::from_iter(
        world
            .rooms()
            .filter(|room| has_mounted_vents(&room.value))
            .map(|row| row.key),
    );
    assert_eq!(mounted, [CERES_ELEVATOR_ROOM]);
    assert_eq!(check_mounted_vents(&world, &starts), Ok(()));
    let ridley = world.room(CERES_RIDLEY_ROOM).unwrap();
    assert_ne!(
        std::iter::once(&ridley.default)
            .chain(ridley.conditional.iter().map(|entry| &entry.version))
            .flat_map(|version| &version.population)
            .position(|entry| entry.family == world::ActorFamily::Ridley),
        None
    );
}

struct SyntheticEnemyRead {
    image: Vec<u8>,
    set: RomAddress,
    population: RomAddress,
}

impl SyntheticEnemyRead {
    fn new() -> Self {
        const SET_END: u16 = 0xffff;
        const POPULATION_END: u16 = 0xffff;
        const SET_BYTES: usize = 4;
        let set = RomAddress::new(0, 0x8100);
        let population = RomAddress::new(0, 0x8200);
        let species = crate::enemy::SpeciesKey::MORPH_BALL_EYE;
        let crate::enemy::SpeciesKey(species_word) = species;
        let end = set.advance(SET_BYTES).unwrap();
        let image = blank_image(
            1 << 22,
            &[
                TestPatch::words(set, &[species_word, 0]),
                TestPatch::words(end, &[SET_END]),
                TestPatch::words(population, &[POPULATION_END, 0]),
                TestPatch::words(species.address(), &[32]),
            ],
        );
        Self {
            image,
            set,
            population,
        }
    }

    fn with_first_species(self, species: u16) -> Self {
        Self {
            image: patched_image(&self.image, &[TestPatch::words(self.set, &[species])]),
            ..self
        }
    }

    fn decoded(&self) -> RoomState {
        let unused = RomAddress::new(0, 0);
        let TilesetIndex(tileset) = tileset_index(CERES_ELEVATOR).unwrap();
        let size = Screens {
            width: 1,
            height: 1,
        };
        RoomState {
            at: unused,
            level: room::LevelData {
                at: unused,
                bytes: Vec::new(),
            },
            layers: crate::level::Level {
                layer1: std::iter::repeat_n(data::level::Block::default(), size.blocks()).collect(),
                layer2: None,
            },
            tileset,
            music: room::Music { data: 0, track: 0 },
            fx: unused,
            enemy_population: self.population,
            enemy_set: self.set,
            layer2_scroll: [0; 2],
            scroll: unused,
            scroll_areas: Vec::from([data::level::ScrollArea::Red]),
            special_xray_blocks: unused,
            main_code: unused,
            plm_population: unused,
            plms: data::plm::PlmPopulation::default(),
            scroll_lists: crate::plm::ScrollLists(Vec::new()),
            library_background: unused,
            setup_code: RomAddress::new(ROOM_BANK, 0x91bc),
        }
    }
}

#[test]
fn room_configuration_selects_tile_admission() {
    use super::{EnemyTiles, NativeRoom};
    let synthetic = SyntheticEnemyRead::new();
    let image = Lorom::new(&synthetic.image);
    let invented = NativeRoom::new(RoomId(241), 0x8700, EnemyTiles::None);
    let state = synthetic.decoded();
    check_absent_tiles(image, invented, state.clone());
    let species = EnemyTileSource::Species(MORPH_BALL_EYE);
    let cached = TileSheet(Vec::from([data::assets::art::Tile::default()]));
    let mut sheets = cached_sheets(species, &cached);
    let initial = NativeRoom {
        enemy_tiles: EnemyTiles::Initial,
        ..invented
    };
    let starting = version(image, one_screen(initial), state.clone(), &mut sheets).unwrap();
    assert_eq!(
        starting
            .starting_enemy_tiles
            .iter()
            .map(|patch| patch.source)
            .collect::<Vec<_>>(),
        [EnemyTileSource::Common, species]
    );
    assert_eq!(starting.door_enemy_tiles.as_slice(), []);
    let other = NativeRoom {
        id: RoomId(242),
        ..initial
    };
    let moved = version(image, one_screen(other), state.clone(), &mut sheets).unwrap();
    assert_eq!(moved.starting_enemy_tiles, starting.starting_enemy_tiles);
    check_passage_tiles(image, invented, state, &mut sheets);
    assert_eq!(sheets.get(&species), Some(&cached));
    assert_eq!(sheets.get(&EnemyTileSource::Common), Some(&cached));
}

fn cached_sheets(species: EnemyTileSource, cached: &TileSheet) -> EnemySheets {
    [EnemyTileSource::Common, species]
        .into_iter()
        .map(|source| (source, cached.clone()))
        .collect()
}

fn check_absent_tiles(image: Lorom<'_>, invented: super::NativeRoom, state: RoomState) {
    let mut sheets = EnemySheets::new();
    let absent = version(image, one_screen(invented), state, &mut sheets).unwrap();
    assert_eq!(absent.starting_enemy_tiles.as_slice(), []);
    assert_eq!(absent.door_enemy_tiles.as_slice(), []);
    assert_eq!(sheets.len(), 0, "sheets must be empty");
    assert_eq!(absent.enemies.first().unwrap().species, MORPH_BALL_EYE);
}

fn check_passage_tiles(
    image: Lorom<'_>,
    invented: super::NativeRoom,
    state: RoomState,
    sheets: &mut EnemySheets,
) {
    let room = super::NativeRoom {
        enemy_tiles: super::EnemyTiles::Passage,
        ..invented
    };
    let passage = version(image, one_screen(room), state, sheets).unwrap();
    assert_eq!(passage.starting_enemy_tiles.as_slice(), []);
    assert_eq!(
        passage.door_enemy_tiles.as_slice(),
        [data::assets::actors::DoorEnemyTiles {
            first_sprite_tile: data::assets::art::TileRef(0x100),
            source: EnemyTileSource::Species(MORPH_BALL_EYE),
        }]
    );
}

fn morph_gated_room(synthetic: &SyntheticEnemyRead, address: u16) -> room::Room {
    room::Room {
        key: crate::room::RoomKey::from_room_pointer(address),
        index: 0,
        area: data::room::Area::Ceres,
        map_position: data::room::MapPosition::default(),
        size: Screens {
            width: 1,
            height: 1,
        },
        scrollers: data::room::Scrollers { up: 0, down: 0 },
        cre: 0,
        doors: room::DoorList {
            at: synthetic.set,
            doors: Vec::new(),
        },
        conditional: Vec::from([room::ConditionalState {
            condition: room::Condition::MorphBall,
            state: synthetic.decoded(),
        }]),
        default: synthetic.decoded(),
    }
}

#[test]
fn room_configuration_reaches_every_version() {
    use super::{EnemyTiles, NativeRoom};
    let synthetic = SyntheticEnemyRead::new();
    let image = Lorom::new(&synthetic.image);
    let source = NativeRoom::new(RoomId(242), 0x8700, EnemyTiles::Passage);
    let room = morph_gated_room(&synthetic, source.address);
    let species = EnemyTileSource::Species(MORPH_BALL_EYE);
    let mut imported = ImportedWorld {
        enemy_sheets: BTreeMap::from([(species, TileSheet::default())]),
        doorways: BTreeMap::new(),
    };
    let loaded = from_decoded(
        image,
        NamedRoom {
            configuration: source,
            name: "test",
        },
        room,
        &mut imported,
    )
    .unwrap();
    let [conditional] = loaded
        .conditional
        .as_array::<1>()
        .expect("expected one conditional version");
    assert_eq!(
        conditional.condition,
        world::Condition::Has(world::Item::MorphBall)
    );
    let expected = [data::assets::actors::DoorEnemyTiles {
        first_sprite_tile: data::assets::art::TileRef(0x100),
        source: species,
    }];
    assert_eq!(conditional.version.door_enemy_tiles, expected);
    assert_eq!(loaded.default.door_enemy_tiles, expected);
    assert_eq!(conditional.version.starting_enemy_tiles.as_slice(), []);
    assert_eq!(loaded.default.starting_enemy_tiles.as_slice(), []);
}

#[test]
fn selected_reader_refusal_precedes_population() {
    use super::{EnemyTiles, NativeRoom};

    let synthetic = SyntheticEnemyRead::new();
    let image = Lorom::new(&synthetic.image);
    let known = NativeRoom::new(RoomId(243), 0x8800, EnemyTiles::Passage);
    let source = one_screen(known);
    let malformed = RoomState {
        enemy_population: RomAddress::new(0, 1),
        ..synthetic.decoded()
    };
    let mut sheets = EnemySheets::new();
    let state = synthetic.decoded();
    let missing = version(image, source, state, &mut sheets).unwrap_err();
    assert_eq!(missing.why, Why::Unknown);
    assert_eq!(sheets.len(), 0, "sheets must be empty");

    let delayed = version(image, source, malformed.clone(), &mut sheets).unwrap_err();
    assert_eq!(delayed, missing);
    let skip = VersionSource {
        room: NativeRoom {
            enemy_tiles: EnemyTiles::None,
            ..known
        },
        ..source
    };
    let population = version(image, skip, malformed, &mut sheets).unwrap_err();
    assert_ne!(population, missing);
    assert_eq!(population.why, Why::Unknown);
    assert_eq!(sheets.len(), 0, "sheets must be empty");

    check_unknown_species(synthetic, source, &mut sheets, &missing);
}

fn check_unknown_species(
    synthetic: SyntheticEnemyRead,
    source: VersionSource,
    sheets: &mut EnemySheets,
    missing: &Refused,
) {
    let image = Lorom::new(&synthetic.image);
    let normal = synthetic.decoded();
    let species = EnemyTileSource::Species(MORPH_BALL_EYE);
    let _ = sheets.insert(species, TileSheet::default());
    assert_eq!(version(image, source, normal, sheets).err(), None);

    let unknown_species = synthetic.with_first_species(1);
    let unknown = version(
        Lorom::new(&unknown_species.image),
        source,
        unknown_species.decoded(),
        sheets,
    )
    .unwrap_err();
    assert_eq!(unknown.why, Why::Unknown);
    assert_ne!(&unknown, missing);
}

const fn one_screen(room: super::NativeRoom) -> VersionSource {
    VersionSource {
        room,
        size: Screens {
            width: 1,
            height: 1,
        },
    }
}

#[test]
#[ignore = "requires the player's ROM"]
fn the_original_profile_needs_every_loaded_room_and_doorway() {
    let image = crate::rom::required_rom();
    let world = import(image.lorom(), &LOADED).unwrap();
    let missing = import(image.lorom(), LOADED.get(1..).unwrap()).unwrap();
    assert_eq!(
        super::check_cartridge(&missing),
        Err(room_refusal(MORPH_BALL_ROOM, "required room", Why::Unknown))
    );
    let rooms = world.rooms().cloned().map(without_doors).collect();
    let held = World::with_enemy_sheets(rooms, Vec::new(), world.enemy_sheets().clone()).unwrap();
    assert_eq!(
        super::check_cartridge(&held),
        Err(Refused::new("doorway 0", Why::Unknown))
    );
}

fn without_doors(mut row: world::RoomRow) -> world::RoomRow {
    row.value.doors.clear();
    row
}
