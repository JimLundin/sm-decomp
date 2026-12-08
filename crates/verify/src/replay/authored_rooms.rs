mod doors;
mod movement;
mod terrain;

use data::assets::{
    Rooms,
    world::{self, DoorRule, Doorway, RoomSetup, ScreenCoordinate, Version, World},
};
use data::id::RoomId;
use data::level::{Block, ScrollArea};
use game::production::{played::passage, room_loading};
use serde::Deserialize;
use serde::de::{DeserializeOwned, IgnoredAny};
use types::DoorwayId;
use types::{Heading, Pair};

const SOURCE: RoomId = RoomId(200);
const ENTRY: DoorwayId = DoorwayId(200);
const VECTORS: &str = include_str!("../../../../scenarios/vectors/world-blocks.toml");

#[derive(Deserialize)]
struct Vectors<T> {
    vector: Vec<T>,
}

#[derive(Deserialize)]
struct Named {
    id: String,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Row<T> {
    Shaped(T),
    Other(IgnoredAny),
}

fn case<T: DeserializeOwned>(id: &str) -> T {
    let names: Vectors<Named> = toml::from_str(VECTORS).unwrap();
    let rows: Vectors<Row<T>> = toml::from_str(VECTORS).unwrap();
    names
        .vector
        .iter()
        .zip(rows.vector)
        .find_map(|(name, row)| match row {
            Row::Shaped(case) if name.id == id => Some(case),
            Row::Shaped(_) | Row::Other(_) => None,
        })
        .unwrap()
}

fn authored_room(width: u16, height: u16) -> (Rooms, world::Room) {
    let assets = super::cartridge::load(&super::played::tests::sources().rom).unwrap();
    let rooms = assets.rooms;
    let template = rooms.world.room(world::rooms::CERES_ELEVATOR_ROOM).unwrap();
    let size = data::room::Screens {
        width: u8::try_from(width.div_ceil(16)).unwrap(),
        height: u8::try_from(height.div_ceil(16)).unwrap(),
    };
    let screens = usize::from(size.width)
        .checked_mul(usize::from(size.height))
        .unwrap();
    let version = Version {
        level: vec![Block::default(); size.blocks()],
        scrolls: vec![ScrollArea::Blue; screens],
        tileset: template.default.tileset,
        back: world::Back::Level,
        plms: data::plm::PlmPopulation::default(),
        enemies: Vec::new(),
        starting_enemy_tiles: Vec::new(),
        door_enemy_tiles: Vec::new(),
        ceres_doors: Vec::new(),
        ceres_ridley: None,
        ceres_vents: Vec::new(),
        other_actors: Vec::new(),
        setup: RoomSetup::Nothing,
    };
    let source = world::Room {
        id: SOURCE,
        place: template.place,
        size,
        scrollers: template.scrollers,
        item_lighting: world::ItemLighting::Lit,
        doors: Vec::new(),
        conditional: Vec::new(),
        default: version,
    };
    (rooms, source)
}

fn doorway(id: DoorwayId, room: RoomId, way: Heading) -> Doorway {
    Doorway {
        id,
        room,
        rule: DoorRule::Nothing,
        arrival: world::Arrival {
            way,
            view: Pair {
                x: ScreenCoordinate(0),
                y: ScreenCoordinate(0),
            },
            speed: None,
            spawn: None,
        },
    }
}

fn install(
    rooms: &mut Rooms,
    source: world::Room,
    mut others: Vec<world::Room>,
    mut doors: Vec<Doorway>,
) {
    others.push(source);
    doors.push(doorway(ENTRY, SOURCE, Heading::Right));
    rooms.world = World::new(others, doors).unwrap();
}

fn geometry(room: &passage::Room) -> game::production::world::MovementWorld {
    game::production::world::MovementWorld::new(
        room.blocks.cells.clone(),
        room.content.clone(),
        room.enemies.clone(),
    )
    .unwrap()
}

fn load(rooms: &Rooms) -> Result<passage::Room, room_loading::LoadFault> {
    load_through(rooms, ENTRY)
}

/// The room loader's content of the authored rooms, with no flashback rooms.
fn loader(
    rooms: &Rooms,
) -> Result<rooms::loader::LoaderContent, game::content::loader::ContentFault> {
    let no_room = rooms::intro_rooms::state::CollisionGrid {
        size: rooms::intro_rooms::state::GridSize {
            columns: 0,
            rows: 0,
        },
        cells: Vec::new(),
    };
    let flashbacks = rooms::loader::FlashbackRooms {
        fight: no_room.clone(),
        discovery: no_room,
    };
    game::content::loader::loader_content(rooms, flashbacks, |_| None)
}

fn load_through(
    rooms: &Rooms,
    through: DoorwayId,
) -> Result<passage::Room, room_loading::LoadFault> {
    use room_loading::LoadFault;
    use rooms::doors::RoomCall;
    use rooms::loader::{LoadCue, LoadKind, LoadTurn, PlayRoom, RoomLoadState};

    let loader = loader(rooms).map_err(LoadFault::Content)?;
    let owner_sets = game::content::loader::owner_sets().map_err(LoadFault::Content)?;
    let progress = session::progress::Progress::default();
    let mut room = passage::Room::before_start([types::ScreenKind::Closed; tilemap::SCREEN_COUNT])
        .ok_or(LoadFault::Geometry)?;
    let mut map = hud::Room {
        cell: Pair { x: 0, y: 0 },
        blocks: Pair { x: 0, y: 0 },
    };
    let mut palettes = render::Palettes {
        current: render::Palette([render::Colour::BLACK; render::PALETTE_SLOTS]),
        target: render::Palette([render::Colour::BLACK; render::PALETTE_SLOTS]),
    };
    let mut random = shared_random::RandomSequence {
        number: shared_random::RandomNumber(0),
    };
    let mut load = RoomLoadState::new(LoadKind::Passage(through));
    let mut door_cells = Vec::new();
    for call in [
        RoomCall::LeaveRoom,
        RoomCall::BuildRoom(through),
        RoomCall::FetchTiles,
        RoomCall::FetchContents,
    ] {
        let turn = LoadTurn {
            cue: LoadCue::Call(call),
            content: &loader,
            owner_sets: &owner_sets,
            run: &progress,
            stage: actors::ceres::Stage::Calm,
            passage_runs: types::Set::default(),
            answer: None,
        };
        load.turn(
            &mut PlayRoom {
                blocks: &mut room.blocks,
                blocks_content: &mut room.content,
                packed_slopes: &mut room.entry.packed_slopes,
                door_cells: &mut door_cells,
                view: &mut room.entry.view.room,
                camera: &mut room.camera,
                map: &mut map,
                area: &mut room.area,
                palettes: &mut palettes,
                random: &mut random,
            },
            &turn,
        )
        .map_err(LoadFault::Refused)?;
    }
    let destination = load.ready.destination().ok_or(LoadFault::Room(through))?;
    room.id = RoomId(destination.room.0);
    room.entered_through = Some(through);
    Ok(room)
}

#[test]
#[ignore = "player ROM supplies the graphics and palettes for the authored rooms"]
fn redirection_and_sealing_follow_the_reached_door_cells() {
    doors::run(&case("C-door-wide"));
}

#[test]
#[ignore = "player ROM supplies the graphics and palettes for the authored rooms"]
fn movement_uses_the_loaded_and_restored_terrain() {
    terrain::run(&case("C-terrain-wide"));
    terrain::run(&case("C-terrain-missing"));
}

#[test]
#[ignore = "player ROM supplies the graphics and palettes for the authored rooms"]
fn played_passage_preserves_sealed_doors_and_samus_placement_across_restore() {
    doors::run_live(&case("C-door-wide"));
}
