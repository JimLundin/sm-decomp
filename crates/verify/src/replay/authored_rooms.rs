#![cfg(test)]

mod cache;
mod doors;
mod movement;
mod terrain;

use data::assets::{
    Rooms,
    world::{self, DoorRule, Doorway, RoomSetup, ScreenCoordinate, Version, World},
};
use data::level::{Block, ScrollArea};
use game::production::{
    played::{self, passage},
    room_loading,
};
use rooms::loader::RoomId;
use serde::Deserialize;
use serde::de::{DeserializeOwned, IgnoredAny};
use types::DoorwayId;
use types::{Heading, Pair};

const SOURCE: RoomId = RoomId(200);
const ENTRY: DoorwayId = DoorwayId(200);
const VECTORS: &str = include_str!("../../../../scenarios/vectors/world-blocks.toml");

#[derive(Deserialize)]
struct Vectors<T> {
    vector: Vec<Row<T>>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Row<T> {
    Shaped(T),
    Other(IgnoredAny),
}

fn case<T: DeserializeOwned>(id: &str, id_of: impl Fn(&T) -> &str) -> T {
    let rows: Vectors<T> = toml::from_str(VECTORS).unwrap();
    rows.vector
        .into_iter()
        .filter_map(Row::shaped)
        .find(|shaped| id_of(shaped) == id)
        .unwrap()
}

impl<T> Row<T> {
    fn shaped(self) -> Option<T> {
        match self {
            Self::Shaped(shaped) => Some(shaped),
            Self::Other(_) => None,
        }
    }
}

fn assets() -> data::assets::Content {
    super::cartridge::load(&super::played::tests::sources().rom).unwrap()
}

fn authored_room(rooms: &Rooms, width: u16, height: u16) -> world::Room {
    let template = rooms.world.room(world::rooms::CERES_ELEVATOR_ROOM).unwrap();
    let size = data::room::Screens {
        width: u8::try_from(width.div_ceil(16)).unwrap(),
        height: u8::try_from(height.div_ceil(16)).unwrap(),
    };
    let screens = usize::from(size.width)
        .checked_mul(usize::from(size.height))
        .unwrap();
    let version = Version {
        music: data::assets::music::room_music(0, 0).unwrap(),
        level: Vec::from_iter(std::iter::repeat_n(Block::default(), size.blocks())),
        scrolls: Vec::from_iter(std::iter::repeat_n(ScrollArea::Blue, screens)),
        tileset: template.default.tileset,
        back: world::Back::Level,
        plms: data::plm::PlmPopulation::default(),
        enemies: Vec::new(),
        starting_enemy_tiles: Vec::new(),
        door_enemy_tiles: Vec::new(),
        population: Vec::new(),
        setup: RoomSetup::Nothing,
    };
    world::Room {
        name: "source".to_owned(),
        place: template.place,
        size,
        scrollers: template.scrollers,
        item_lighting: world::ItemLighting::Lit,
        doors: Vec::new(),
        conditional: Vec::new(),
        default: version,
    }
}

fn doorway(id: DoorwayId, room: RoomId, way: Heading) -> world::DoorwayRow {
    world::DoorwayRow {
        key: id,
        value: Doorway {
            escape_route: rooms::doors::EscapeRoute::Elsewhere,
            destination: world::Destination::Room { room, doorway: id },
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
        },
    }
}

fn install(
    rooms: Rooms,
    source: world::Room,
    others: Vec<world::RoomRow>,
    doors: Vec<world::DoorwayRow>,
) -> Rooms {
    let world = World::new(
        others
            .into_iter()
            .chain([world::RoomRow {
                key: SOURCE,
                value: source,
            }])
            .collect(),
        doors
            .into_iter()
            .chain([doorway(ENTRY, SOURCE, Heading::Right)])
            .collect(),
    )
    .unwrap();
    Rooms { world, ..rooms }
}

fn geometry(room: &passage::Room) -> game::production::world::MovementWorld {
    game::production::world::MovementWorld::new(
        room.blocks.cells.clone(),
        room.content.clone(),
        room.enemies.clone(),
    )
    .unwrap()
}

fn load(
    rooms: &Rooms,
    program: &actors::door::DoorProgram,
) -> Result<passage::Room, played::Fault> {
    load_through(rooms, program, ENTRY)
}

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
    game::content::loader::loader_content(rooms, flashbacks)
}

fn load_through(
    rooms: &Rooms,
    program: &actors::door::DoorProgram,
    through: DoorwayId,
) -> Result<passage::Room, played::Fault> {
    use room_loading::LoadFault;

    let content = |fault| played::Fault::Load(LoadFault::Content(fault));
    let loader = loader(rooms).map_err(content)?;
    let ceres_colours = game::content::loader::ceres_colours(&rooms.actors);
    let progress = session::progress::Progress::default();
    let turn = rooms::loader::LoadTurn {
        load: rooms::loader::RoomLoad::Passage {
            doorway: through,
            work_starts: rooms::doors::Phase::POPULATION_WORK_STARTS,
        },
        content: &loader,
        run: &progress,
    };
    let destination = passage::load(
        passage::LoadSource {
            world: &rooms.world,
            turn,
        },
        passage::Leaving::default(),
        &rooms::loader::LoadCarry {
            palettes: render::Palettes::BLACK,
            random: shared_random::RandomSequence {
                number: shared_random::RandomNumber(0),
            },
        },
        passage::Placing {
            warning: actors::warning::WarningRules::REFERENCE,
            ceres_colours: &ceres_colours,
            door_program: program,
            stage: actors::population::stage::Stage::Calm,
        },
    )?;
    Ok(destination.room)
}

#[test]
#[ignore = "player ROM supplies the graphics and palettes for the authored rooms"]
fn redirection_and_sealing_follow_the_reached_door_cells() {
    doors::run(&case("C-door-wide", doors::DoorCase::id));
}

#[test]
#[ignore = "player ROM supplies the graphics and palettes for the authored rooms"]
fn movement_uses_the_loaded_and_restored_terrain() {
    terrain::run(&case("C-terrain-wide", terrain::TerrainCase::id));
    terrain::run(&case("C-terrain-missing", terrain::TerrainCase::id));
}

#[test]
#[ignore = "player ROM supplies the graphics and palettes for the authored rooms"]
fn played_passage_preserves_sealed_doors_and_samus_placement_across_restore() {
    doors::run_live(&case("C-door-wide", doors::DoorCase::id));
}
