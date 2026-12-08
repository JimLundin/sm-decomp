use super::{LoadFault, Rooms, Run, door_cells, load, room};

use core::num::Wrapping;
use data::assets::actors::{
    Actors, CERES_DOOR, CERES_RIDLEY, CeresDoorColours, CeresRidleyColours, EnemyGraphics, Species,
    SpriteRow,
};
use data::assets::art::{Colour, PaletteSet, RowColours as Row};
use data::assets::samus::palettes::{BeamPalette, SamusPalettes, Suits};
use data::assets::tilesets::{Tileset, Tilesets};
use data::assets::world::{
    Arrival, CeresRidleyPlacement, Conditional, Door, DoorCellPlacement, DoorEntry, DoorRule,
    Doorway, Heading, ItemLighting, MapPlace, Pair, PlacedDoor, Room, RoomSetup, ScreenCoordinate,
    Version, World,
};
use data::id::{RoomId, SpeciesId, TilesetId};
use data::level::slope::{COLUMNS, Shape, Slopes, Square, Surface};
use data::level::{Block, ScrollArea};
use data::room::{Area, Screens, Scrollers};
use render::{PALETTE_SLOTS, Palettes};
use rooms::doors::{Leads, RoomCall};
use types::DoorwayId;
use types::Side;

const fn test_random() -> shared_random::RandomSequence {
    shared_random::RandomSequence {
        number: shared_random::RandomNumber(0),
    }
}

const ROOM: RoomId = RoomId(1);
const CHOSEN: DoorwayId = DoorwayId(1);
const OTHER: DoorwayId = DoorwayId(2);

fn version(tileset: u16) -> Version {
    let block = |at: usize| match at {
        1 => Block::new(0x8000, 0),
        18 => Block::new(0x9000, 5),
        _ => Block::default(),
    };
    Version {
        level: (0..256).map(block).collect(),
        scrolls: vec![ScrollArea::Blue],
        tileset: TilesetId(tileset),
        back: data::assets::world::Back::Level,
        plms: data::plm::PlmPopulation::default(),
        enemies: vec![EnemyGraphics {
            species: CERES_DOOR,
            row: SpriteRow::new(2).unwrap(),
        }],
        starting_enemy_tiles: Vec::new(),
        door_enemy_tiles: Vec::new(),
        ceres_doors: vec![placed(DoorEntry::Door(Side::Left))],
        ceres_ridley: None,
        ceres_vents: Vec::new(),
        other_actors: Vec::new(),
        setup: RoomSetup::CeresHaze,
    }
}

fn placed(kind: DoorEntry) -> data::assets::world::CeresDoorPlacement {
    data::assets::world::CeresDoorPlacement {
        slot: 0,
        kind,
        position: types::Pair {
            x: Wrapping(128),
            y: Wrapping(64),
        },
    }
}

fn tileset(id: u16, bits: u16) -> Tileset {
    Tileset {
        id: TilesetId(id),
        palettes: PaletteSet::from(vec![Row([Colour::new(bits).unwrap(); 16])]),
        ..Tileset::default()
    }
}

fn rooms() -> Rooms {
    rooms_of(version(1), version(0))
}

fn fixture_doors() -> Vec<PlacedDoor> {
    vec![
        PlacedDoor {
            exit: Door::To(CHOSEN),
            footprint: [0, 1]
                .map(|version| DoorCellPlacement {
                    version,
                    cell: types::Cell { x: 1, y: 1 },
                    flag: false,
                })
                .to_vec(),
        },
        PlacedDoor {
            exit: Door::To(OTHER),
            footprint: Vec::new(),
        },
    ]
}

fn rooms_of(chosen: Version, default: Version) -> Rooms {
    let doorway = |id| Doorway {
        id,
        room: ROOM,
        arrival: Arrival {
            way: Heading::Right,
            view: Pair {
                x: ScreenCoordinate(0),
                y: ScreenCoordinate(0),
            },
            speed: None,
            spawn: None,
        },
        rule: DoorRule::Nothing,
    };
    let room = Room {
        id: ROOM,
        place: MapPlace {
            area: Area::Ceres,
            x: 0,
            y: 0,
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
        doors: fixture_doors(),
        conditional: vec![Conditional {
            condition: data::assets::world::Condition::EnteredBy(CHOSEN),
            version: chosen,
        }],
        default,
    };
    Rooms {
        world: World::new(vec![room], vec![doorway(CHOSEN), doorway(OTHER)]).unwrap(),
        starts: data::assets::start::Starts::default(),
        tilesets: Tilesets {
            sets: vec![tileset(0, 0x0011), tileset(1, 0x0022)],
            ..Tilesets::default()
        },
        actors: Actors {
            species: (0..=CERES_RIDLEY.0)
                .map(|id| Species {
                    id: SpeciesId(id),
                    palette: Some(Row([Colour::new(0x0100 | id).unwrap(); 16])),
                })
                .collect(),
            common: Row([Colour::new(0x0055).unwrap(); 16]),
            flash: Row([Colour::new(0x0044).unwrap(); 16]),
            ceres_doors: CeresDoorColours {
                calm: [Colour::new(0x0066).unwrap(); 15],
                escape: [Colour::new(0x0077).unwrap(); 15],
            },
            ceres_ridley: CeresRidleyColours {
                door: Row([Colour::new(0x00c0).unwrap(); 16]),
                baby: Row([Colour::new(0x00c1).unwrap(); 16]),
                rest: [Colour::new(0x00c2).unwrap(); 15],
                glow1: [Colour::new(0x00c3).unwrap(); 15],
                glow2: [Colour::new(0x00c4).unwrap(); 15],
                glow3: [Colour::new(0x00c5).unwrap(); 15],
                ..CeresRidleyColours::default()
            },
            ..Actors::default()
        },
        slopes: Slopes::from_shapes(
            [Shape::Square(Square {
                solid: [false, false, true, true],
            }); 5]
                .into_iter()
                .chain(
                    [Shape::Surface(Surface {
                        tops: [8; COLUMNS],
                        factor: 0x0100,
                    }); 27],
                )
                .collect(),
        ),
        reactions: data::blocks::Reactions::default(),
        samus: SamusPalettes {
            suits: Suits {
                power: Row([Colour::new(0x0088).unwrap(); 16]),
                varia: Row([Colour::new(0x0099).unwrap(); 16]),
                gravity: Row([Colour::new(0x00aa).unwrap(); 16]),
            },
            hurt: Row([Colour::new(0x00ab).unwrap(); 16]),
            cinematic_grey: Row([Colour::new(0x00ac).unwrap(); 16]),
            beams: vec![BeamPalette {
                beams: types::Set::default(),
                palette: Row([Colour::new(0x00bb).unwrap(); 16]),
            }],
        },
    }
}

fn lit(bits: u16) -> [render::Colour; PALETTE_SLOTS] {
    [render::Colour::new(bits).unwrap(); PALETTE_SLOTS]
}

fn loaded(call: RoomCall, through: DoorwayId) -> Result<Palettes, LoadFault> {
    loaded_with(call, through, &session::progress::Progress::default())
}

fn loaded_with(
    call: RoomCall,
    through: DoorwayId,
    progress: &session::progress::Progress,
) -> Result<Palettes, LoadFault> {
    loaded_from(call, through, progress, &rooms())
}

fn loaded_from(
    call: RoomCall,
    through: DoorwayId,
    progress: &session::progress::Progress,
    rooms: &Rooms,
) -> Result<Palettes, LoadFault> {
    let mut palette = Palettes {
        current: render::Palette(lit(0)),
        target: render::Palette(lit(0x0033)),
    };
    load(
        Some(call),
        through,
        Run {
            progress,
            ceres: actors::ceres::Stage::Calm,
        },
        rooms,
        &mut palette,
    )
    .map(|()| palette)
}

fn row(colours: &[render::Colour; PALETTE_SLOTS], row: usize) -> &[render::Colour] {
    &colours.as_chunks::<16>().0[8..][row]
}

#[test]
fn fetching_the_contents_sets_the_sprite_rows_and_shows_her_shots_colours() {
    let palette = loaded(RoomCall::FetchContents, CHOSEN).unwrap();
    let colours = |bits| [render::Colour::new(bits).unwrap(); 16];
    assert_eq!(row(&palette.current.0, 6), colours(0x00bb));
    assert_eq!(palette.current.0[..224], lit(0)[..224]);
    assert_eq!(palette.current.0[240..], lit(0)[240..]);
    let goal = &palette.target.0;
    assert_eq!(goal[..128], lit(0x0033)[..128]);
    assert_eq!(row(goal, 0), colours(0x0044));
    assert_eq!(row(goal, 1), colours(0x0033));
    assert_eq!(row(goal, 2), colours(0x0100 | CERES_DOOR.0));
    assert_eq!(row(goal, 4), colours(0x0088));
    assert_eq!(row(goal, 5), colours(0x0055));
    assert_eq!(row(goal, 6), colours(0x00bb));
    assert_eq!(row(goal, 7)[0], colours(0x0033)[0]);
    assert_eq!(row(goal, 7)[1..], colours(0x0066)[1..]);
}

#[test]
fn her_suit_is_the_gravity_suits_over_the_varias_and_beams_with_no_palette_load_nothing() {
    let mut progress = session::progress::Progress::default();
    progress.inventory.items_switched_on[types::Item::VariaSuit] = true;
    let varia = loaded_with(RoomCall::FetchContents, CHOSEN, &progress).unwrap();
    progress.inventory.items_switched_on[types::Item::GravitySuit] = true;
    let gravity = loaded_with(RoomCall::FetchContents, CHOSEN, &progress).unwrap();
    assert_eq!(row(&varia.target.0, 4)[0].bits(), 0x0099);
    assert_eq!(row(&gravity.target.0, 4)[0].bits(), 0x00aa);
    progress.inventory.beams_switched_on[types::Beam::Charge] = true;
    assert!(loaded_with(RoomCall::FetchContents, CHOSEN, &progress).is_ok());
    progress.inventory.beams_switched_on[types::Beam::Wave] = true;
    assert_eq!(
        loaded_with(RoomCall::FetchContents, CHOSEN, &progress),
        Err(LoadFault::Beams)
    );
}

#[test]
fn fetching_the_tiles_heads_the_colours_for_the_chosen_versions_tileset() {
    let palette = loaded(RoomCall::FetchTiles, CHOSEN).unwrap();
    let (tileset, rest) = palette.target.0.split_at(16);
    assert_eq!(tileset, &lit(0x0022)[..16]);
    assert_eq!(rest, &lit(0x0033)[16..]);
    assert_eq!(palette.current.0, lit(0));
    let palette = loaded(RoomCall::FetchTiles, OTHER).unwrap();
    assert_eq!(palette.target.0[..16], lit(0x0011)[..16]);
}

#[test]
fn a_new_games_start_loads_its_default_version_over_the_goal_it_began_with() {
    let began = lit(0x0066);
    let started = super::start(
        ROOM,
        Run {
            progress: &session::progress::Progress::default(),
            ceres: actors::ceres::Stage::Calm,
        },
        &rooms(),
        &began,
        &[types::ScreenKind::Closed; tilemap::SCREEN_COUNT],
        &mut test_random(),
    )
    .unwrap();
    let colours = |bits| [render::Colour::new(bits).unwrap(); 16];
    let goal = &started.goal;
    assert_eq!(goal[..16], lit(0x0011)[..16]);
    assert_eq!(goal[16..128], began[16..128]);
    assert_eq!(row(goal, 0), colours(0x0044));
    assert_eq!(row(goal, 2), colours(0x0100 | CERES_DOOR.0));
    assert_eq!(row(goal, 5), colours(0x0055));
    assert_eq!(started.actors.doors.len(), 1);
    assert_eq!(
        door_cells(
            &rooms().world,
            started.room.id,
            &started.room.blocks.cells,
            &started.room.content
        ),
        Err(LoadFault::DoorNotListed(ROOM)),
        "the fixture's door at place 5 is past the room's two doors"
    );
    assert_eq!(started.map.1, Area::Ceres);
    assert_eq!(
        super::start(
            RoomId(9),
            Run {
                progress: &session::progress::Progress::default(),
                ceres: actors::ceres::Stage::Calm,
            },
            &rooms(),
            &began,
            &[types::ScreenKind::Closed; tilemap::SCREEN_COUNT],
            &mut test_random(),
        )
        .map(|_| ()),
        Err(LoadFault::Start)
    );
}

#[test]
fn the_other_calls_leave_the_colours() {
    let palette = loaded(RoomCall::BuildRoom(types::DoorwayId(CHOSEN.0)), CHOSEN).unwrap();
    assert_eq!(palette.target.0, lit(0x0033));
}

#[test]
fn a_doorway_outside_the_world_loads_nothing() {
    assert_eq!(
        loaded(RoomCall::FetchTiles, DoorwayId(9)),
        Err(LoadFault::Room(DoorwayId(9)))
    );
}

fn built(rooms: &Rooms) -> Result<super::Room, LoadFault> {
    let before = [types::ScreenKind::Closed; tilemap::SCREEN_COUNT];
    let progress = session::progress::Progress::default();
    let run = Run {
        progress: &progress,
        ceres: actors::ceres::Stage::Calm,
    };
    room(CHOSEN, run, rooms, &before)
}

#[test]
fn building_the_room_gives_its_blocks_its_doors_by_cell_and_its_screens() {
    let built = built(&rooms()).unwrap();
    let at = |x, y| geometry(&built).one(types::Cell { x, y }).unwrap();
    assert_eq!(at(1, 0), types::Block::Solid);
    assert_eq!(at(0, 0), types::Block::Air);
    assert_eq!(
        at(1, 1),
        types::Block::Air,
        "a door to a room lets her through"
    );
    assert_eq!(
        at(2, 1),
        types::Block::Solid,
        "a door the room lacks doesn't"
    );
    assert_eq!(
        door_cells(
            &rooms().world,
            built.id,
            &built.blocks.cells,
            &built.content
        ),
        Err(LoadFault::DoorNotListed(ROOM)),
        "a door block whose place the room's doors lack is content the world rules out"
    );
    let mut cells = built.blocks.cells.clone();
    cells.get_mut(types::Cell { x: 2, y: 1 }).unwrap().kind = types::room_cell::CellKind::Solid;
    let cells: Vec<_> = door_cells(&rooms().world, built.id, &cells, &built.content)
        .unwrap()
        .iter()
        .map(|door| match door.leads {
            Leads::Doorway { doorway, .. } => (door.cell, Some(doorway)),
            Leads::Nowhere => (door.cell, None),
        })
        .collect();
    assert_eq!(
        cells,
        [(types::Cell { x: 1, y: 1 }, Some(types::DoorwayId(CHOSEN.0)))]
    );
    assert_eq!(
        built.camera,
        camera::Room::new(
            core::iter::once(types::ScreenKind::Short)
                .chain([types::ScreenKind::Closed; tilemap::SCREEN_COUNT - 1])
                .collect(),
            types::Pair { x: 1, y: 1 },
            camera::Heights {
                while_not_rising: core::num::Wrapping(0x70),
                while_rising: core::num::Wrapping(0xa0),
            },
        )
        .unwrap()
    );
}

fn reached_door(world: &World, grid: &super::Room, reached: &[types::Cell]) -> Option<DoorwayId> {
    let door_cells = door_cells(world, ROOM, &grid.blocks.cells, &grid.content).unwrap();
    let reached = reached
        .iter()
        .map(|&cell| types::Touch {
            cell,
            way: types::Way::Move(Heading::Right),
        })
        .collect::<Vec<_>>();
    rooms::doors::FrameOfPlay {
        reached: &reached,
        door_cells: &door_cells,
        here_dark: false,
    }
    .door_gone_through()
    .map(|door| door.doorway)
}

#[test]
fn an_authored_footprint_routes_its_active_cells_through_one_exit() {
    let mut rooms = rooms();
    let mut source = rooms.world.room(ROOM).unwrap().clone();
    let destination = RoomId(2);
    let mut away = source.clone();
    away.id = destination;
    source.conditional[0].version.level[18] = Block::default();
    source.default.level[18] = Block::default();
    let placed = |cell| DoorCellPlacement {
        version: 0,
        cell,
        flag: false,
    };
    let cells = [1, 2, 3].map(|y| types::Cell { x: 1, y });
    let nowhere = types::Cell { x: 2, y: 1 };
    let other_door = types::Cell { x: 3, y: 1 };
    source.doors.resize_with(128, || PlacedDoor {
        exit: Door::Nowhere,
        footprint: Vec::new(),
    });
    let mut wide = source.doors[0].clone();
    source.doors[0].footprint = vec![placed(other_door)];
    wide.footprint = cells.map(placed).to_vec();
    source.doors.push(wide);
    source.doors.push(PlacedDoor {
        exit: Door::Nowhere,
        footprint: vec![
            placed(nowhere),
            DoorCellPlacement {
                version: 1,
                ..placed(cells[0])
            },
        ],
    });
    let first = *rooms.world.doorway(CHOSEN).unwrap();
    let mut other = *rooms.world.doorway(OTHER).unwrap();
    other.room = destination;
    other.arrival.way = Heading::Left;
    other.arrival.view.x = ScreenCoordinate(2);
    let target_spawn = Pair {
        x: Wrapping(112 << 16),
        y: Wrapping(208 << 16),
    };
    other.arrival.spawn = Some(target_spawn);
    let join = |source| World::new(vec![source, away.clone()], vec![first, other]).unwrap();
    rooms.world = join(source.clone());
    let built_before = built(&rooms).unwrap();

    for cell in cells {
        assert_eq!(
            reached_door(&rooms.world, &built_before, &[cell]),
            Some(CHOSEN)
        );
    }

    source.doors[128].exit = Door::To(OTHER);
    rooms.world = join(source);
    let mut after = built(&rooms).unwrap();
    for cell in cells {
        assert_eq!(geometry(&after).one(cell), Ok(types::Block::Air));
        let through = reached_door(&rooms.world, &after, &[cell]).unwrap();
        assert_eq!(through, OTHER);
        assert_eq!(super::entered_room(&rooms.world, through), Ok(destination));
        let arrival = super::arrival(&rooms.world, through).unwrap();
        assert_eq!(arrival.way, Heading::Left);
        assert_eq!(arrival.view.x, Wrapping(512));
        assert_eq!(arrival.spawn, Some(target_spawn));
    }
    assert_eq!(geometry(&after).one(nowhere), Ok(types::Block::Solid));
    assert_eq!(reached_door(&rooms.world, &after, &[nowhere]), None);

    for (touches, selected) in [
        ([cells[0], other_door], CHOSEN),
        ([other_door, cells[0]], OTHER),
        ([cells[0], nowhere], OTHER),
    ] {
        assert_eq!(reached_door(&rooms.world, &after, &touches), Some(selected));
    }

    check_restored_seal(&rooms, &mut after, cells);
}

fn check_restored_seal(rooms: &Rooms, after: &mut super::Room, cells: [types::Cell; 3]) {
    let open = after.blocks.cells.get(cells[1]).unwrap().clone();
    let mut sealed = open.clone();
    sealed.kind = types::room_cell::CellKind::Solid;
    *after.blocks.cells.get_mut(cells[1]).unwrap() = sealed.clone();
    let checkpoint = after.checkpoint();
    let mut fresh = built(rooms).unwrap();
    assert_eq!(geometry(&fresh).one(cells[1]), Ok(types::Block::Air));
    assert_eq!(fresh.blocks.cells.get(cells[1]), Some(&open));
    fresh.restore(&checkpoint).unwrap();
    assert_eq!(fresh.blocks.cells.get(cells[1]), Some(&sealed));
    for (cell, passage, collision) in [
        (cells[0], Some(OTHER), types::Block::Air),
        (cells[1], None, types::Block::Solid),
        (cells[2], Some(OTHER), types::Block::Air),
    ] {
        assert_eq!(reached_door(&rooms.world, &fresh, &[cell]), passage);
        assert_eq!(geometry(after).one(cell), Ok(collision));
        assert_eq!(geometry(&fresh).one(cell), Ok(collision));
    }
}

fn no_actors() -> super::CeresActors {
    let door = |kind, facing| {
        actors::ceres::CeresDoor::place(
            kind,
            facing,
            placed(DoorEntry::ShaftDoor).position,
            actors::ceres::Stage::Calm,
        )
        .door
    };
    super::CeresActors {
        slots: super::ActorSlots {
            vents: vec![],
            doors: vec![0],
        },
        vents: Vec::new(),
        mounted_vents: Vec::new(),
        ridley: None,
        doors: vec![door(actors::ceres::DoorKind::Door, Side::Left)],
        shaft_overlay: None,
    }
}

fn ridleys_room() -> Version {
    let mut ridley = version(1);
    ridley.ceres_ridley = Some(CeresRidleyPlacement {
        slot: 0,
        position: Pair {
            x: Wrapping(0x80),
            y: Wrapping(0x80),
        },
    });
    ridley.enemies.push(EnemyGraphics {
        species: CERES_RIDLEY,
        row: SpriteRow::new(1).unwrap(),
    });
    ridley.ceres_doors = vec![data::assets::world::CeresDoorPlacement {
        slot: 1,
        ..placed(DoorEntry::RidleyDoor)
    }];
    ridley.setup = RoomSetup::CeresRidleyHaze;
    ridley
}

#[test]
fn ridleys_room_places_him_first_and_the_door_of_his_room_unless_he_is_beaten() {
    fn run(progress: &session::progress::Progress) -> Run<'_> {
        Run {
            progress,
            ceres: actors::ceres::Stage::Calm,
        }
    }
    let mut progress = session::progress::Progress::default();
    let rooms = rooms_of(ridleys_room(), version(0));
    let actors = super::ceres_actors(CHOSEN, run(&progress), &rooms, &mut test_random()).unwrap();
    let placing = actors.ridley.unwrap();
    assert_eq!(placing.stage, actors::ceres::Stage::Calm);
    assert_eq!(placing.boss, actors::ceres::Boss::CeresRidley);
    assert_eq!(actors.doors.len(), 1);
    assert_eq!(actors.doors[0].kind, actors::ceres::DoorKind::RidleyDoor);
    assert_eq!(actors.doors[0].facing, Side::Right);
    progress.defeated[types::Area::Ceres][types::BossKind::MainBoss] = true;
    let beaten = super::ceres_actors(CHOSEN, run(&progress), &rooms, &mut test_random()).unwrap();
    assert_eq!(beaten.ridley, None);
    let mut unplaced = ridleys_room();
    unplaced.ceres_ridley = None;
    assert_eq!(
        super::ceres_actors(
            CHOSEN,
            run(&progress),
            &rooms_of(unplaced, version(0)),
            &mut test_random()
        ),
        Err(LoadFault::OtherActors)
    );
}

#[test]
fn his_placing_sets_his_rooms_colours_and_the_door_of_his_room_takes_its_own_palette() {
    let progress = session::progress::Progress::default();
    let rooms = rooms_of(ridleys_room(), version(0));
    let goal = loaded_from(RoomCall::FetchContents, CHOSEN, &progress, &rooms)
        .unwrap()
        .target
        .0;
    let colours = |bits| [render::Colour::new(bits).unwrap(); 16];
    assert_eq!(row(&goal, 1), colours(0x0100 | CERES_RIDLEY.0));
    assert_eq!(row(&goal, 2)[0], colours(0x00c0)[0]);
    assert_eq!(row(&goal, 2)[1..], colours(0x0066)[1..]);
    assert_eq!(row(&goal, 3), colours(0x00c1));
    assert_eq!(row(&goal, 7)[0], colours(0x0033)[0]);
    assert_eq!(row(&goal, 7)[1..], colours(0)[1..]);
}

#[test]
fn the_shafts_overlay_is_placed_and_sets_the_doors_colours() {
    let progress = session::progress::Progress::default();
    let run = Run {
        progress: &progress,
        ceres: actors::ceres::Stage::Calm,
    };
    let mut shaft = version(1);
    shaft.ceres_doors = vec![
        placed(DoorEntry::Overlay),
        placed(DoorEntry::Door(Side::Left)),
    ];
    let rooms = rooms_of(shaft, version(0));
    let actors = super::ceres_actors(CHOSEN, run, &rooms, &mut test_random()).unwrap();
    assert_eq!(
        actors.shaft_overlay,
        Some(placed(DoorEntry::Overlay).position)
    );
    assert_eq!(actors.doors.len(), 1);
    let mut overlay = version(1);
    overlay.ceres_doors = vec![placed(DoorEntry::Overlay)];
    let goal = loaded_from(
        RoomCall::FetchContents,
        CHOSEN,
        &progress,
        &rooms_of(overlay, version(0)),
    )
    .unwrap()
    .target
    .0;
    assert_eq!(
        row(&goal, 7)[1..],
        [render::Colour::new(0x0066).unwrap(); 15]
    );
}

#[test]
fn a_version_placing_another_actor_places_no_doors() {
    let mut other = version(1);
    other.enemies[0].species = SpeciesId(0);
    let progress = session::progress::Progress::default();
    let run = Run {
        progress: &progress,
        ceres: actors::ceres::Stage::Calm,
    };
    let rooms = rooms_of(other, version(0));
    assert_eq!(
        super::ceres_actors(CHOSEN, run, &rooms, &mut test_random()),
        Err(LoadFault::OtherActors)
    );
    assert_eq!(
        super::ceres_actors(OTHER, run, &rooms, &mut test_random()),
        Ok(no_actors())
    );
}

#[test]
fn a_rooms_scroll_cell_and_stand_in_start_through_the_blocks_and_a_placed_loop_is_refused() {
    use data::plm::{Extension, PlmEntry, PlmKind, ScrollChange, ScrollChangesId};
    use types::room_cell::{CellKind, Mark, MarkMeaning, ReactingMark, StandInWay};
    let at = |x, y| types::Cell { x, y };
    let entry = |kind, x, y| PlmEntry { kind, x, y };
    let mut placing = version(1);
    placing.plms.scroll_changes = vec![vec![ScrollChange {
        screen: 0,
        area: ScrollArea::Red,
    }]];
    placing.plms.entries = vec![
        entry(PlmKind::Scroll(ScrollChangesId(0)), 3, 2),
        entry(PlmKind::Extension(Extension::Left), 5, 2),
    ];
    let room = built(&rooms_of(placing.clone(), version(0))).unwrap();
    let cells = &room.blocks.cells;
    let scroll = cells.get(at(3, 2)).unwrap();
    assert_eq!(
        scroll.kind,
        data::level::cell::cell_kind(data::level::BlockKind::SpecialAir(data::level::Bts(0)))
    );
    assert!(matches!(
        &scroll.mark,
        Mark::Reacting(ReactingMark {
            means: MarkMeaning::Scroll,
            ..
        })
    ));
    let changes: Vec<_> = room
        .blocks
        .places
        .0
        .iter()
        .filter_map(|place| {
            if let tilemap::Place::Scroll(scroll) = place {
                Some((scroll.cell, scroll.changes.clone()))
            } else {
                None
            }
        })
        .collect();
    assert_eq!(
        changes,
        [(
            at(3, 2),
            vec![tilemap::ScreenChange {
                screen: at(0, 0),
                becomes: types::ScreenKind::Closed,
            }]
        )]
    );
    let stand_in = cells.get(at(5, 2)).unwrap();
    assert_eq!(stand_in.kind, CellKind::StandIn(StandInWay::Across));
    assert_eq!(stand_in.mark, Mark::Reach(1));
    assert_eq!(
        geometry(&room).one(at(5, 2)),
        Ok(types::Block::StandsFor(types::GridCell::new(6, 2)))
    );
    placing
        .plms
        .entries
        .push(entry(PlmKind::Extension(Extension::Right), 6, 2));
    assert_eq!(
        built(&rooms_of(placing, version(0))),
        Err(LoadFault::Geometry),
        "two placed stand-ins naming each other loop"
    );
}

#[test]
fn a_version_placing_unplaced_plms_or_a_short_level_builds_no_room() {
    let mut item = version(1);
    item.plms.entries.push(data::plm::PlmEntry {
        kind: data::plm::PlmKind::Item(data::plm::ItemPlm::MorphBall, 0),
        x: 0,
        y: 0,
    });
    assert_eq!(
        built(&rooms_of(item, version(0))),
        Err(LoadFault::UnplacedPart)
    );
    let mut short = version(1);
    short.level.pop();
    assert_eq!(
        built(&rooms_of(short, version(0))),
        Err(LoadFault::Content(
            crate::content::loader::ContentFault::Geometry
        ))
    );
}

fn geometry(room: &super::Room) -> crate::production::world::MovementWorld {
    crate::production::world::MovementWorld::new(
        room.blocks.cells.clone(),
        room.content.clone(),
        Vec::new(),
    )
    .unwrap()
}
