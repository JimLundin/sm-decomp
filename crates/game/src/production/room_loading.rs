use crate::content::loader;
use data::assets::world::{self, ItemLighting, World};
use rooms::doors::{DoorCell, ItemVisibility, Unlisted};
use rooms::loader::{DoorwayPlan, LoaderContent, RoomVersion};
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
    Tileset,
    Refused(rooms::RoomLoadRefusal),
    Start,
    Geometry,
    ShaftSeed,
    HazeColour(effects::haze::HazeColour),
}

pub fn door_cells(
    loader: &LoaderContent,
    here: data::id::RoomId,
    cells: &tilemap::RoomCells,
    content: &tilemap::RoomContent,
) -> Result<Vec<DoorCell>, LoadFault> {
    DoorCell::of_room(cells, content, |exit| Ok(entered(loader, exit)?.items_dark)).map_err(
        |unlisted| match unlisted {
            Unlisted::Refused(_) => LoadFault::DoorNotListed(here),
            Unlisted::Beyond(fault) => fault,
        },
    )
}

pub fn items_dark(world: &World, here: data::id::RoomId) -> Result<ItemVisibility, LoadFault> {
    let room = world.room(here).ok_or(LoadFault::NotInWorld(here))?;
    Ok((room.item_lighting == ItemLighting::Dark).into())
}

fn entered(loader: &LoaderContent, through: DoorwayId) -> Result<&DoorwayPlan, LoadFault> {
    loader
        .doorways
        .get(&through)
        .ok_or(LoadFault::Room(through))
}

pub fn area_entered(loader: &LoaderContent, through: DoorwayId) -> Result<types::Area, LoadFault> {
    let room = loader.rooms.get(&entered(loader, through)?.room);
    room.map(|plan| plan.area).ok_or(LoadFault::Room(through))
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
        escape_route: doorway.escape_route(),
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
