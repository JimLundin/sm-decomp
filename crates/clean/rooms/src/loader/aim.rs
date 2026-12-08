use actors::ActorFamily;
use render::RowColours;
use session::progress::{Progress, Version};
use tilemap::{Placement, RoomCells, ScreensSize};
use types::room_cell::{CellKind, DoorPlace, Mark};
use types::{DoorwayId, Pair};

use crate::loader::content::{
    DoorwayPlan, LoaderContent, RoomPlan, StartPlacePlan, Tileset, VersionPlan, VersionScreens,
};
use crate::loader::request::{Entrance, RoomId, RoomLoadRefusal, RoomLoadRequest};
use crate::loader::state::LoadKind;

#[derive(Clone, Copy, Debug)]
pub struct Aim<'c> {
    pub room_id: RoomId,
    pub room: &'c RoomPlan,
    pub doorway: Option<(DoorwayId, &'c DoorwayPlan)>,
    pub place: Option<&'c StartPlacePlan>,
}

#[derive(Clone, Copy, Debug)]
pub struct Resolved<'c> {
    pub version: &'c VersionPlan,
    pub tileset: &'c Tileset,
    pub beam: &'c RowColours,
    pub size: ScreensSize,
}

const fn refuse_if(refused: bool, refusal: RoomLoadRefusal) -> Result<(), RoomLoadRefusal> {
    if refused { Err(refusal) } else { Ok(()) }
}

pub fn aim(
    kind: LoadKind,
    content: &LoaderContent,
    other_doorway: bool,
) -> Result<Aim<'_>, RoomLoadRefusal> {
    let (asked, entrance) = match kind {
        LoadKind::Passage(doorway) => (None, Entrance::Doorway(doorway)),
        LoadKind::Start(RoomLoadRequest::Into { room, entrance }) => (Some(room), entrance),
        LoadKind::Start(RoomLoadRequest::Named(start)) => {
            let named = content.named_starts[start].ok_or(RoomLoadRefusal::UnsupportedStart)?;
            (Some(named.room), Entrance::Place(named.place))
        }
    };
    let place = match entrance {
        Entrance::Doorway(_) => None,
        Entrance::Place(place) => asked
            .and_then(|room| content.rooms.get(&room))
            .and_then(|room| room.start_place(place)),
    };
    let entered_by = match entrance {
        Entrance::Doorway(doorway) => Some(doorway),
        Entrance::Place(_) => place.and_then(|place| place.doorway),
    };
    let doorway = entered_by
        .map(|id| {
            content
                .doorways
                .get(&id)
                .map(|plan| (id, plan))
                .ok_or(RoomLoadRefusal::UnknownDoorway)
        })
        .transpose()?;
    refuse_if(other_doorway, RoomLoadRefusal::OtherDoorway)?;
    let room_id = asked
        .or_else(|| doorway.map(|(_, plan)| plan.room))
        .ok_or(RoomLoadRefusal::UnknownRoom)?;
    let room = content
        .rooms
        .get(&room_id)
        .ok_or(RoomLoadRefusal::UnknownRoom)?;
    let into_other = asked.is_some() && doorway.is_some_and(|(_, plan)| plan.room != room_id);
    refuse_if(into_other, RoomLoadRefusal::DoorwayIntoOtherRoom)?;
    let place_unknown = matches!(entrance, Entrance::Place(_)) && place.is_none();
    refuse_if(place_unknown, RoomLoadRefusal::UnknownStartPlace)?;
    Ok(Aim {
        room_id,
        room,
        doorway,
        place,
    })
}

fn has_door_cell(cells: &RoomCells, door: DoorPlace) -> bool {
    cells.cells().iter().any(|cell| {
        cell.kind == CellKind::Door && matches!(cell.mark, Mark::Door(mark) if mark.door == door)
    })
}

fn screens_not_room_size(version: &VersionPlan, size: Pair<u8>) -> bool {
    let screens = usize::from(size.x).saturating_mul(usize::from(size.y));
    match &version.screens {
        VersionScreens::Table(_) => false,
        VersionScreens::Own(own) => own.len() != screens,
    }
}

pub fn resolve<'c>(
    aim: &Aim<'c>,
    version: Version,
    content: &'c LoaderContent,
    run: &Progress,
) -> Result<Resolved<'c>, RoomLoadRefusal> {
    let plan = aim
        .room
        .version(version)
        .ok_or(RoomLoadRefusal::UnknownVersion)?;
    let tileset = content
        .tilesets
        .get(&plan.tileset)
        .ok_or(RoomLoadRefusal::UnknownTileset)?;
    let unknown_species = plan
        .species
        .iter()
        .any(|listed| !content.species.contains_key(&listed.species));
    refuse_if(unknown_species, RoomLoadRefusal::UnknownSpecies)?;
    let Pair { x: across, y: down } = aim.room.size;
    refuse_if(
        screens_not_room_size(plan, aim.room.size),
        RoomLoadRefusal::ScreensNotRoomSize,
    )?;
    let size = ScreensSize::new(across, down).ok_or(RoomLoadRefusal::CameraRoom)?;
    let outside = plan
        .placements
        .iter()
        .filter_map(Placement::cell)
        .any(|cell| plan.cells.get(cell).is_none());
    refuse_if(outside, RoomLoadRefusal::PlacementOutside)?;
    let exit_alone = plan
        .blocks
        .doors
        .iter()
        .any(|exit| !has_door_cell(&plan.cells, exit.key));
    refuse_if(exit_alone, RoomLoadRefusal::ExitWithoutDoorCell)?;
    let beam = content
        .her
        .beam(&run.inventory.beams_switched_on)
        .ok_or(RoomLoadRefusal::NoBeamRow)?;
    let part_not_taken = plan
        .placements
        .iter()
        .any(|placement| matches!(placement, Placement::OtherPart));
    refuse_if(part_not_taken, RoomLoadRefusal::PartNotTaken)?;
    let family_not_taken = plan
        .population
        .iter()
        .any(|resident| matches!(resident.family, ActorFamily::Other(_)));
    refuse_if(family_not_taken, RoomLoadRefusal::FamilyNotTaken)?;
    Ok(Resolved {
        version: plan,
        tileset,
        beam,
        size,
    })
}
