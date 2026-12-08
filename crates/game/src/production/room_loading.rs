use crate::content::loader;
use data::assets::world::{self, ItemLighting, World};
use data::room::Area;
use rooms::doors::{DoorCell, Unlisted};
use rooms::loader::RoomVersion;
use session::progress::Version;
use types::DoorwayId;

pub use data::assets::Rooms;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadFault {
    Content(loader::ContentFault),
    CameraRoom(camera::RoomError),
    Room(DoorwayId),
    NotInWorld(data::id::RoomId),
    DoorNotListed(data::id::RoomId),
    Area(Area),
    Tileset,
    Refused(rooms::RoomLoadRefusal),
    Start,
    Geometry,
    ShaftSeed,
}

pub fn door_cells(
    world: &World,
    here: data::id::RoomId,
    cells: &tilemap::RoomCells,
    content: &tilemap::RoomContent,
) -> Result<Vec<DoorCell>, LoadFault> {
    world.room(here).ok_or(LoadFault::NotInWorld(here))?;
    DoorCell::of_room(cells, content, |exit| {
        items_dark(world, entered_room(world, exit)?)
    })
    .map_err(|unlisted| match unlisted {
        Unlisted::Refused(_) => LoadFault::DoorNotListed(here),
        Unlisted::Beyond(fault) => fault,
    })
}

pub fn items_dark(world: &World, here: data::id::RoomId) -> Result<bool, LoadFault> {
    let room = world.room(here).ok_or(LoadFault::NotInWorld(here))?;
    Ok(room.item_lighting == ItemLighting::Dark)
}

fn entered_room(world: &World, through: DoorwayId) -> Result<data::id::RoomId, LoadFault> {
    world
        .doorway(through)
        .map(|doorway| doorway.room)
        .ok_or(LoadFault::Room(through))
}

pub fn area_entered(world: &World, through: DoorwayId) -> Result<types::Area, LoadFault> {
    let room = entered_room(world, through)?;
    let area = world.room(room).ok_or(LoadFault::Room(through))?.place.area;
    types::Area::try_from(area).map_err(LoadFault::Area)
}

pub fn arrival(world: &World, through: DoorwayId) -> Result<rooms::doors::Arrival, LoadFault> {
    let doorway = world.doorway(through).ok_or(LoadFault::Room(through))?;
    Ok(rooms::doors::Arrival {
        way: doorway.arrival.way,
        view: types::Pair {
            x: doorway.arrival.view.x.pixels(),
            y: doorway.arrival.view.y.pixels(),
        },
        speed: doorway.arrival.speed,
        spawn: doorway.arrival.spawn,
    })
}

#[must_use]
pub fn version(world: &World, destination: RoomVersion) -> Option<&world::Version> {
    let room = world.room(data::id::RoomId(destination.room.0))?;
    let place = match destination.version {
        Version::Conditional(place) => place,
        Version::Default => room.conditional.len(),
    };
    room.version(place)
}

pub(crate) const SPRITE_ROWS_FROM: usize = 8;

pub(crate) fn door_goal(
    colours: actors::ceres::DoorColours,
    sets: &enum_map::EnumMap<actors::ceres::ColourSet, render::SeenColours>,
    owner_sets: &render::OwnerSets,
    goal: &mut render::Palette,
) -> Result<(), render::NoOwnerSet> {
    use actors::ceres::DoorOwner;
    use data::assets::actors::SpriteRow;
    let row = match colours.over {
        DoorOwner::Doors => SpriteRow::CERES_DOORS,
        DoorOwner::HisDoor => SpriteRow::RIDLEY_DOOR,
    };
    let owner = render::ColourOwner::Actor(render::ActorOwner(u16::from(row.get())));
    goal.lay(owner_sets, owner, &sets[colours.colours].0)
}
