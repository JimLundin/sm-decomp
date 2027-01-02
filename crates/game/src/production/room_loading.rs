use crate::content::loader;
use data::assets::world::{self, World};
use rooms::doors::{DoorCell, ItemVisibility, Unlisted};
use rooms::loader::{DoorwayPlan, LoaderContent, RoomId, RoomVersion};
use types::DoorwayId;

pub use data::assets::Rooms;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadFault {
    Content(loader::ContentFault),
    CameraRoom(camera::RoomError),
    Room(DoorwayId),
    NotInWorld(RoomId),
    DoorNotListed(RoomId),
    Tileset,
    Refused(rooms::RoomLoadRefusal),
    Start,
    Geometry,
    ShaftSeed,
    HazeColour(effects::haze::HazeColour),
}

pub fn door_cells(
    loader: &LoaderContent,
    here: RoomId,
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

pub fn items_dark(world: &World, here: RoomId) -> Result<ItemVisibility, LoadFault> {
    let room = world.room(here).ok_or(LoadFault::NotInWorld(here))?;
    Ok(loader::item_visibility(Some(room.item_lighting)))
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
    let door = world.doorway(through).ok_or(LoadFault::Room(through))?;
    let doorway = loader::arrival_doorway(world, door).ok_or(LoadFault::Room(through))?;
    Ok(rooms::doors::Arrival {
        way: doorway.arrival.way,
        view: types::Pair {
            x: doorway.arrival.view.x.pixels(),
            y: doorway.arrival.view.y.pixels(),
        },
        speed: doorway.arrival.speed,
        spawn: doorway.arrival.spawn,
        escape_route: door.escape_route,
    })
}

#[must_use]
pub fn version(world: &World, destination: RoomVersion) -> Option<&world::Version> {
    world.room(destination.room)?.selected(destination.version)
}
