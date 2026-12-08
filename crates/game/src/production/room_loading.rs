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

/// The cartridge's version of a destination the load chose.
#[must_use]
pub fn version(world: &World, destination: RoomVersion) -> Option<&world::Version> {
    let room = world.room(data::id::RoomId(destination.room.0))?;
    let place = match destination.version {
        Version::Conditional(place) => place,
        Version::Default => room.conditional.len(),
    };
    room.version(place)
}

/// Lays the doors' colours over the palette row the cartridge gives their palette.
pub(crate) fn door_goal(
    colours: actors::ceres::DoorColours,
    actors: &data::assets::actors::Actors,
    goal: &mut [render::Colour; render::PALETTE_SLOTS],
) {
    use actors::ceres::{ColourSet, DoorPalette};
    use data::assets::actors::SpriteRow;
    use data::assets::art::ROW_COLOURS;
    let shades = match colours.set {
        ColourSet::Calm => &actors.ceres_doors.calm,
        ColourSet::Escape => &actors.ceres_doors.escape,
    };
    let row = match colours.palette {
        DoorPalette::Doors => SpriteRow::CERES_DOORS,
        DoorPalette::Own => SpriteRow::RIDLEY_DOOR,
    };
    let sprite_rows_from = 8;
    let rows = goal.as_chunks_mut::<ROW_COLOURS>().0.iter_mut();
    if let Some(target) = rows.skip(sprite_rows_from).nth(usize::from(row.get())) {
        for (place, &colour) in target.iter_mut().skip(1).zip(shades) {
            *place = colour;
        }
    }
}
