use actors::ActorFamily;
use render::{ColourOwner, OwnerSets, SeenColours};
use session::progress::{Condition, EnteredRoom, Progress, RoomStates, Version};
use tilemap::Placement;
use types::DoorwayId;

use crate::loader::content::{DoorwayPlan, RoomPlan, StartPlacePlan, Tileset, VersionPlan};
use crate::loader::geometry::{BuiltRoom, LoaderContent};
use crate::loader::request::{Entrance, RoomId, RoomLoadRefusal, RoomLoadRequest, RoomVersion};

#[derive(Clone, Copy, Debug)]
pub struct RoomAndEntrance<'c> {
    pub room_id: RoomId,
    pub room: &'c RoomPlan,
    pub doorway: Option<(DoorwayId, &'c DoorwayPlan)>,
    pub place: Option<&'c StartPlacePlan>,
}

#[derive(Clone, Debug)]
pub struct ContentsColours<'c> {
    pub beam: &'c SeenColours,
    pub species: Vec<(ColourOwner, &'c SeenColours)>,
}

#[derive(Clone, Debug)]
pub struct Chosen<'c> {
    pub destination: RoomVersion,
    pub plan: &'c VersionPlan,
    pub tileset: &'c Tileset,
    pub built: &'c BuiltRoom,
    pub colours: ContentsColours<'c>,
}

fn doorway(
    content: &LoaderContent,
    id: DoorwayId,
) -> Result<(DoorwayId, &DoorwayPlan), RoomLoadRefusal> {
    content
        .doorways
        .get(&id)
        .map(|plan| (id, plan))
        .ok_or(RoomLoadRefusal::UnknownDoorway)
}

fn room(content: &LoaderContent, id: RoomId) -> Result<&RoomPlan, RoomLoadRefusal> {
    content.rooms.get(&id).ok_or(RoomLoadRefusal::UnknownRoom)
}

fn tileset<'c>(
    content: &'c LoaderContent,
    plan: &VersionPlan,
) -> Result<&'c Tileset, RoomLoadRefusal> {
    content
        .tilesets
        .get(&plan.tileset)
        .ok_or(RoomLoadRefusal::UnknownTileset)
}

fn species_colours<'c>(
    content: &'c LoaderContent,
    plan: &VersionPlan,
    sets: &OwnerSets,
) -> Result<Vec<(ColourOwner, &'c SeenColours)>, RoomLoadRefusal> {
    let species = plan
        .species
        .iter()
        .map(|listed| {
            content
                .species
                .get(&listed.species)
                .map(|colours| (listed.owner, colours))
                .ok_or(RoomLoadRefusal::UnknownSpecies)
        })
        .collect::<Result<Vec<_>, _>>()?;
    for &(owner, _) in &species {
        sets.holds(owner)
            .map_err(RoomLoadRefusal::UnknownColourOwner)?;
    }
    Ok(species)
}

fn beam<'c>(
    content: &'c LoaderContent,
    run: &Progress,
) -> Result<&'c SeenColours, RoomLoadRefusal> {
    content
        .her
        .beam(&run.inventory.beams_switched_on)
        .ok_or(RoomLoadRefusal::NoBeamColours)
}

fn every_part_and_family_taken(plan: &VersionPlan) -> Result<(), RoomLoadRefusal> {
    let part_not_taken = plan
        .placements
        .iter()
        .any(|placement| matches!(placement, Placement::OtherPart));
    if part_not_taken {
        return Err(RoomLoadRefusal::PartNotTaken);
    }
    let family_not_taken = plan
        .population
        .iter()
        .any(|entry| matches!(entry.family, ActorFamily::Other { .. }));
    if family_not_taken {
        return Err(RoomLoadRefusal::FamilyNotTaken);
    }
    Ok(())
}

impl<'c> RoomAndEntrance<'c> {
    pub fn through(id: DoorwayId, content: &'c LoaderContent) -> Result<Self, RoomLoadRefusal> {
        let entered = doorway(content, id)?;
        let room_id = entered.1.room;
        Ok(Self {
            room_id,
            room: room(content, room_id)?,
            doorway: Some(entered),
            place: None,
        })
    }

    pub fn start(
        request: RoomLoadRequest,
        content: &'c LoaderContent,
    ) -> Result<Self, RoomLoadRefusal> {
        let (room_id, entrance) = match request {
            RoomLoadRequest::Into { room, entrance } => (room, entrance),
            RoomLoadRequest::Named(start) => {
                let named = content.named_starts[start].ok_or(RoomLoadRefusal::UnsupportedStart)?;
                (named.room, Entrance::Place(named.place))
            }
        };
        let plan = content.rooms.get(&room_id);
        let place = match entrance {
            Entrance::Doorway(_) => None,
            Entrance::Place(place) => plan.and_then(|plan| plan.start_place(place)),
        };
        let entered_by = match entrance {
            Entrance::Doorway(id) => Some(id),
            Entrance::Place(_) => place.and_then(|place| place.doorway),
        };
        let entered = entered_by.map(|id| doorway(content, id)).transpose()?;
        let plan = room(content, room_id)?;
        if matches!(entered, Some((_, leads)) if leads.room != room_id) {
            return Err(RoomLoadRefusal::DoorwayIntoOtherRoom);
        }
        if matches!(entrance, Entrance::Place(_)) && place.is_none() {
            return Err(RoomLoadRefusal::UnknownStartPlace);
        }
        Ok(Self {
            room_id,
            room: plan,
            doorway: entered,
            place,
        })
    }

    fn version_the_run_chooses(&self, run: &Progress) -> Version {
        let conditions: Vec<Condition> = self
            .room
            .versions
            .iter()
            .map(|version| version.condition)
            .collect();
        let entered = EnteredRoom {
            area: self.room.area,
            entered_by: self.doorway.map(|(id, _)| id),
        };
        RoomStates {
            conditional: &conditions,
        }
        .choose(run, entered)
    }

    pub fn choose(
        &self,
        content: &'c LoaderContent,
        sets: &OwnerSets,
        run: &Progress,
    ) -> Result<Chosen<'c>, RoomLoadRefusal> {
        let version = self.version_the_run_chooses(run);
        let plan = self
            .room
            .version(version)
            .ok_or(RoomLoadRefusal::UnknownVersion)?;
        let tileset = tileset(content, plan)?;
        let species = species_colours(content, plan, sets)?;
        let destination = RoomVersion {
            room: self.room_id,
            version,
        };
        let built = content.geometry(destination)?;
        let beam = beam(content, run)?;
        every_part_and_family_taken(plan)?;
        Ok(Chosen {
            destination,
            plan,
            tileset,
            built,
            colours: ContentsColours { beam, species },
        })
    }
}
